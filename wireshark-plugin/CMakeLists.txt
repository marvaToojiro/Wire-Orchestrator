# SPDX-License-Identifier: GPL-2.0-or-later
# Wire Orchestrator Agent — the Wireshark plugin.
#
# Two libraries:
#  - wire_orchestrator.so: the plugin Wireshark loads, written against the public plugin
#    interface. No Qt. It loads the panel library beside it. With Wireshark 5 headers it is a
#    "UI" plugin (folder plugins/5-0/ui, the GUI only); with 4.6 headers an "epan" plugin
#    (folder plugins/4-6/epan, loaded by tshark too, where it stays quiet).
#  - wire_orchestrator_ui/libwire_orchestrator_ui: the agent's panel (C++/Qt, inside Wireshark's
#    main window) linked with the Rust core (libwire_orchestrator_core.a, built by cargo).
#
# Configure with the Wireshark and Qt that match the installed Wireshark (see
# docs/INSTALLAZIONE.md): on macOS
#   cmake -S wireshark-plugin -B build -DCMAKE_PREFIX_PATH="$PWD/.qt/6.9.3/macos" \
#         -DWIRESHARK_INCLUDE_DIR=/opt/homebrew/include/wireshark \
#         -DWIRESHARK_APP=/Applications/Wireshark.app

cmake_minimum_required(VERSION 3.20)
project(wire_orchestrator LANGUAGES C CXX)

set(CMAKE_C_STANDARD 11)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()
if(APPLE)
  set(CMAKE_OSX_DEPLOYMENT_TARGET "12.0")
endif()

set(WOA_VERSION "1.0.1")

# ---- Wireshark's headers and version ----
# Either an installed Wireshark's headers (-DWIRESHARK_INCLUDE_DIR=<folder with ws_version.h>) or,
# where no development package exists for the series, the unpacked sources of that very release
# (-DWIRESHARK_SOURCE_DIR=<wireshark-x.y.z>): only headers are read, nothing of it is built.
set(WOA_WS_EXTRA_INCLUDES "")
if(WIRESHARK_SOURCE_DIR)
  if(NOT EXISTS "${WIRESHARK_SOURCE_DIR}/ws_version.h.in")
    message(FATAL_ERROR "WIRESHARK_SOURCE_DIR=${WIRESHARK_SOURCE_DIR} is not an unpacked Wireshark source tree")
  endif()
  file(STRINGS "${WIRESHARK_SOURCE_DIR}/CMakeLists.txt" WS_SRC_VERSION REGEX "^set\\(PROJECT_(MAJOR|MINOR|PATCH)_VERSION [0-9]+\\)")
  string(REGEX REPLACE ".*PROJECT_MAJOR_VERSION ([0-9]+).*" "\\1" WS_SRC_MAJOR "${WS_SRC_VERSION}")
  string(REGEX REPLACE ".*PROJECT_MINOR_VERSION ([0-9]+).*" "\\1" WS_SRC_MINOR "${WS_SRC_VERSION}")
  string(REGEX REPLACE ".*PROJECT_PATCH_VERSION ([0-9]+).*" "\\1" WS_SRC_MICRO "${WS_SRC_VERSION}")
  file(WRITE "${CMAKE_BINARY_DIR}/wireshark-version/ws_version.h"
       "#ifndef __WS_VERSION_H__\n#define __WS_VERSION_H__\n#define WIRESHARK_VERSION_MAJOR ${WS_SRC_MAJOR}\n#define WIRESHARK_VERSION_MINOR ${WS_SRC_MINOR}\n#define WIRESHARK_VERSION_MICRO ${WS_SRC_MICRO}\n#endif\n")
  set(WIRESHARK_INCLUDE_DIR "${CMAKE_BINARY_DIR}/wireshark-version")
  set(WOA_WS_EXTRA_INCLUDES "${WIRESHARK_SOURCE_DIR}" "${WIRESHARK_SOURCE_DIR}/include")
  set(WIRESHARK_UIQT_INCLUDE_DIR "${WIRESHARK_SOURCE_DIR}/ui/plugins/include")
endif()
find_path(WIRESHARK_INCLUDE_DIR NAMES ws_version.h PATHS /opt/homebrew/include/wireshark /usr/local/include/wireshark /usr/include/wireshark "$ENV{WIRESHARK_INCLUDE_DIR}")
if(NOT WIRESHARK_INCLUDE_DIR)
  message(FATAL_ERROR "Wireshark's headers not found: set -DWIRESHARK_INCLUDE_DIR=<folder with ws_version.h>")
endif()
file(STRINGS "${WIRESHARK_INCLUDE_DIR}/ws_version.h" WS_MAJOR_LINE REGEX "WIRESHARK_VERSION_MAJOR")
file(STRINGS "${WIRESHARK_INCLUDE_DIR}/ws_version.h" WS_MINOR_LINE REGEX "WIRESHARK_VERSION_MINOR")
string(REGEX REPLACE ".*MAJOR ([0-9]+).*" "\\1" WS_MAJOR "${WS_MAJOR_LINE}")
string(REGEX REPLACE ".*MINOR ([0-9]+).*" "\\1" WS_MINOR "${WS_MINOR_LINE}")
message(STATUS "Wireshark headers ${WS_MAJOR}.${WS_MINOR} in ${WIRESHARK_INCLUDE_DIR}")
# Wireshark 5 moved the plugin interface (plugin_if.h) out of epan into the GUI's own library:
# its headers are installed in <include>/wireshark/uiqt (ui/plugins/include in the sources).
if(WS_MAJOR GREATER_EQUAL 5)
  set(WOA_PLUGIN_KIND "ui")
  find_path(WIRESHARK_UIQT_INCLUDE_DIR NAMES uiqt_plugin.h PATHS "${WIRESHARK_INCLUDE_DIR}/uiqt" "${WIRESHARK_INCLUDE_DIR}/ui/plugins/include" NO_DEFAULT_PATH)
  if(NOT WIRESHARK_UIQT_INCLUDE_DIR)
    message(FATAL_ERROR "Wireshark ${WS_MAJOR}.${WS_MINOR}: uiqt_plugin.h not found: set -DWIRESHARK_UIQT_INCLUDE_DIR=<folder with uiqt_plugin.h and plugin_if.h>")
  endif()
else()
  set(WOA_PLUGIN_KIND "epan")
  set(WIRESHARK_UIQT_INCLUDE_DIR "")
endif()

find_package(PkgConfig QUIET)
if(PkgConfig_FOUND)
  pkg_check_modules(GLIB QUIET glib-2.0)
endif()
if(NOT GLIB_INCLUDE_DIRS)
  find_path(GLIB_INC NAMES glib.h PATHS /opt/homebrew/include/glib-2.0 /usr/include/glib-2.0 /usr/local/include/glib-2.0)
  find_path(GLIB_CFG NAMES glibconfig.h PATHS /opt/homebrew/lib/glib-2.0/include /usr/lib/x86_64-linux-gnu/glib-2.0/include /usr/lib/glib-2.0/include /usr/local/lib/glib-2.0/include)
  set(GLIB_INCLUDE_DIRS ${GLIB_INC} ${GLIB_CFG})
endif()

# The plugin and the UI resolve Wireshark's and Qt's symbols from the host process: inside
# Wireshark they are already loaded. The plugin links no library of its own (dynamic lookup);
# the UI links the Qt frameworks by their run-path names.
if(APPLE)
  set(WOA_UNDEFINED_FLAGS "-Wl,-undefined,dynamic_lookup")
elseif(NOT WIN32)
  set(WOA_UNDEFINED_FLAGS "-Wl,--allow-shlib-undefined")
endif()

# ---- The plugin ----
add_library(wire_orchestrator MODULE plugin.c)
target_include_directories(wire_orchestrator PRIVATE ${WIRESHARK_INCLUDE_DIR} ${WOA_WS_EXTRA_INCLUDES} ${WIRESHARK_UIQT_INCLUDE_DIR} ${GLIB_INCLUDE_DIRS} ${CMAKE_CURRENT_SOURCE_DIR})
target_compile_definitions(wire_orchestrator PRIVATE WOA_VERSION="${WOA_VERSION}" HAVE_PLUGINS)
set_target_properties(wire_orchestrator PROPERTIES PREFIX "" SUFFIX ".so" OUTPUT_NAME "wire_orchestrator")
if(WIN32)
  set_target_properties(wire_orchestrator PROPERTIES SUFFIX ".dll")
  target_link_libraries(wire_orchestrator PRIVATE ${WIRESHARK_LINK_LIBS})
else()
  target_link_options(wire_orchestrator PRIVATE ${WOA_UNDEFINED_FLAGS})
endif()
if(WIRESHARK_LINK_LIBS AND NOT WIN32)
  target_link_libraries(wire_orchestrator PRIVATE ${WIRESHARK_LINK_LIBS})
endif()

# ---- The panel (Qt) with the Rust core ----
find_package(Qt6 COMPONENTS Core Gui Widgets REQUIRED)
message(STATUS "Qt ${Qt6_VERSION}")

set(RUST_PROFILE "release" CACHE STRING "cargo profile of the core (release or debug)")
set(RUST_TARGET_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../target" CACHE PATH "cargo target folder")
if(WIN32)
  set(WOA_CORE_LIB "${RUST_TARGET_DIR}/${RUST_PROFILE}/wire_orchestrator_core.lib")
else()
  set(WOA_CORE_LIB "${RUST_TARGET_DIR}/${RUST_PROFILE}/libwire_orchestrator_core.a")
endif()
if(NOT EXISTS "${WOA_CORE_LIB}")
  message(FATAL_ERROR "The Rust core isn't built yet: run `cargo build --release --no-default-features` in the project folder first (looked for ${WOA_CORE_LIB})")
endif()

add_library(wire_orchestrator_ui SHARED
  ui/woa_ui.cpp
  ui/woa_core.cpp
  ui/woa_host.cpp
  ui/woa_panel.cpp
  ui/woa_items.cpp
  ui/woa_prefs.cpp
  ui/woa_line.cpp
  ui/woa_style.cpp
  ui/resources.qrc)
target_include_directories(wire_orchestrator_ui PRIVATE ${WIRESHARK_INCLUDE_DIR} ${WOA_WS_EXTRA_INCLUDES} ${WIRESHARK_UIQT_INCLUDE_DIR} ${GLIB_INCLUDE_DIRS} ui)
target_compile_definitions(wire_orchestrator_ui PRIVATE WOA_VERSION="${WOA_VERSION}" QT_NO_KEYWORDS)
target_link_libraries(wire_orchestrator_ui PRIVATE Qt6::Core Qt6::Gui Qt6::Widgets "${WOA_CORE_LIB}")
set_target_properties(wire_orchestrator_ui PROPERTIES OUTPUT_NAME "wire_orchestrator_ui" LIBRARY_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/wire_orchestrator_ui")
if(APPLE)
  # Inside Wireshark.app the Qt frameworks are the app's own (@executable_path/../Frameworks): the
  # library carries only those run paths, never the folder Qt was built against.
  set(WOA_RPATHS "@executable_path/../Frameworks;@loader_path/../../../../Frameworks")
  if(WIRESHARK_APP)
    list(APPEND WOA_RPATHS "${WIRESHARK_APP}/Contents/Frameworks")
  endif()
  set_target_properties(wire_orchestrator_ui PROPERTIES MACOSX_RPATH ON BUILD_WITH_INSTALL_RPATH ON INSTALL_RPATH "${WOA_RPATHS}" INSTALL_NAME_DIR "@rpath")
  target_link_options(wire_orchestrator_ui PRIVATE ${WOA_UNDEFINED_FLAGS})
  target_link_libraries(wire_orchestrator_ui PRIVATE "-framework CoreFoundation" "-framework Security")
elseif(WIN32)
  target_link_libraries(wire_orchestrator_ui PRIVATE ws2_32 userenv bcrypt ntdll ${WIRESHARK_LINK_LIBS})
else()
  target_link_options(wire_orchestrator_ui PRIVATE ${WOA_UNDEFINED_FLAGS})
  target_link_libraries(wire_orchestrator_ui PRIVATE pthread dl m)
endif()

# ---- install: the personal plugin folder of the Wireshark found ----
if(NOT WOA_INSTALL_DIR)
  if(APPLE OR UNIX)
    set(WOA_INSTALL_DIR "$ENV{HOME}/.local/lib/wireshark/plugins/${WS_MAJOR}-${WS_MINOR}/${WOA_PLUGIN_KIND}")
  else()
    set(WOA_INSTALL_DIR "$ENV{APPDATA}/Wireshark/plugins/${WS_MAJOR}.${WS_MINOR}/${WOA_PLUGIN_KIND}")
  endif()
endif()
install(TARGETS wire_orchestrator LIBRARY DESTINATION "${WOA_INSTALL_DIR}")
install(TARGETS wire_orchestrator_ui LIBRARY DESTINATION "${WOA_INSTALL_DIR}/wire_orchestrator_ui" RUNTIME DESTINATION "${WOA_INSTALL_DIR}/wire_orchestrator_ui")
