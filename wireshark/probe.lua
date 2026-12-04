-- SPDX-License-Identifier: GPL-2.0-or-later
-- Probe: which wslua globals exist in this Wireshark build (run with tshark -X lua_script:probe.lua)
local names = {"register_menu","register_packet_menu","gui_enabled","TextWindow","Listener","Dumper","Field","FieldInfo","get_filter","set_filter","apply_filter","retap_packets","reload_packets","redissect_packets","set_color_filter_slot","open_capture_file","browser_open_url","copy_to_clipboard","new_dialog","ProgressDlg","Dir","Pinfo","get_version","MENU_TOOLS_UNSORTED","MENU_ANALYZE_UNSORTED","Struct","Int64","wtap_filetypes","wtap_encaps","register_postdissector","loadfile","os","io","Timer"}
for _, n in ipairs(names) do print(string.format("%-26s %s", n, type(_G[n]))) end
print("version", get_version and get_version() or "?")
print("lua", _VERSION)
