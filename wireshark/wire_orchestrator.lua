-- SPDX-License-Identifier: GPL-2.0-or-later
-- Wire Orchestrator Agent — the Wireshark bridge (a Lua plugin for Wireshark 4.6).
--
-- Wireshark's Lua interface can read every packet of the open capture, write it to a file,
-- add menus and apply a display filter, but it cannot add a panel to the main window, start a
-- timer, or tell which file is open (see docs/FATTIBILITA.md). This plugin therefore:
--   1. exports the open capture (every packet, or only the displayed ones) to a temporary
--      pcapng file, with a small JSON context (filter, selected packet, counts);
--   2. starts (or wakes) the Wire Orchestrator Agent window with that context;
--   3. applies the agent's actions on request: its display filter, a colouring rule on the
--      packets it marked, the file it opened.
--
-- Installed by install.sh (macOS/Linux) or install.ps1 (Windows) into the personal Lua plugin
-- folder, next to agent_path.txt (where the agent's program is). Loads in tshark too, quietly.

local VERSION = "1.0.2"
local MAX_PACKETS = 200000
local MENU = "Wire Orchestrator Agent"

local function script_dir()
    local src = debug.getinfo(1, "S").source or ""
    src = src:gsub("^@", "")
    return src:match("^(.*[/\\])") or "./"
end

local PLUGIN_DIR = script_dir()

local function trim(s)
    return (s or ""):gsub("^%s+", ""):gsub("%s+$", "")
end

local function is_windows()
    return package.config:sub(1, 1) == "\\"
end

local function sep()
    return package.config:sub(1, 1)
end

local function home()
    return os.getenv("HOME") or os.getenv("USERPROFILE") or ""
end

local function temp_dir()
    local d = os.getenv("TMPDIR") or os.getenv("TEMP") or os.getenv("TMP") or "/tmp"
    if d:sub(-1) ~= "/" and d:sub(-1) ~= "\\" then
        d = d .. sep()
    end
    return d
end

local function read_first_line(path)
    local f = io.open(path, "rb")
    if not f then return nil end
    local line = f:read("*l")
    f:close()
    return line and trim(line) or nil
end

local function read_file(path)
    local f = io.open(path, "rb")
    if not f then return nil end
    local text = f:read("*a")
    f:close()
    return text
end

local function write_file(path, text)
    local f = io.open(path, "wb")
    if not f then return false, "non riesco a scrivere " .. path end
    f:write(text)
    f:close()
    return true
end

local function file_exists(path)
    local f = io.open(path, "rb")
    if f then f:close(); return true end
    return false
end

-- Where the agent's program is: agent_path.txt beside this file, the environment, the usual places.
local function agent_path()
    local from_file = read_first_line(PLUGIN_DIR .. "agent_path.txt")
    if from_file and from_file ~= "" then return from_file end
    local env = os.getenv("WIRE_ORCHESTRATOR_AGENT")
    if env and env ~= "" then return env end
    local candidates = {}
    if is_windows() then
        local localapp = os.getenv("LOCALAPPDATA") or (home() .. "\\AppData\\Local")
        candidates[#candidates + 1] = localapp .. "\\WireOrchestrator\\wire-orchestrator-agent.exe"
    else
        candidates[#candidates + 1] = home() .. "/.local/bin/wire-orchestrator-agent"
        candidates[#candidates + 1] = home() .. "/Applications/Wire Orchestrator Agent.app/Contents/MacOS/wire-orchestrator-agent"
        candidates[#candidates + 1] = "/Applications/Wire Orchestrator Agent.app/Contents/MacOS/wire-orchestrator-agent"
        candidates[#candidates + 1] = "/usr/local/bin/wire-orchestrator-agent"
    end
    for _, p in ipairs(candidates) do
        if file_exists(p) then return p end
    end
    return nil
end

local function json_escape(value)
    local s = tostring(value or "")
    s = s:gsub("\\", "\\\\"):gsub('"', '\\"'):gsub("\n", "\\n"):gsub("\r", "\\r"):gsub("\t", "\\t")
    s = s:gsub("[%z\1-\31]", function(c) return string.format("\\u%04x", string.byte(c)) end)
    return s
end

local function jstr(value)
    if value == nil then return "null" end
    return '"' .. json_escape(value) .. '"'
end

local function jnum(value)
    local n = tonumber(value)
    if n == nil or n ~= n then return "null" end
    return tostring(n)
end

local function jbool(value)
    return value and "true" or "false"
end

local frame_number_field = nil
pcall(function() frame_number_field = Field.new("frame.number") end)

local function current_frame_number()
    if not frame_number_field then return nil end
    local ok, v = pcall(frame_number_field)
    if not ok or v == nil then return nil end
    local n = tonumber(tostring(v.value or v))
    if n and n > 0 then return n end
    return nil
end

local function current_filter()
    local ok, f = pcall(get_filter)
    if ok and f then return f end
    return ""
end

local function stamp()
    return tostring(os.time()) .. "-" .. tostring(math.random(100000, 999999))
end

-- Export the open capture to `path` (every packet, or only those the display filter shows),
-- with a Dumper opened on the first packet; returns how many were written.
local function export_capture(path, only_displayed)
    local filter = ""
    if only_displayed then
        filter = current_filter()
    end
    local count = 0
    local truncated = false
    local dumper = nil
    local err = nil
    local listener = Listener.new("frame", filter ~= "" and filter or nil)
    listener.packet = function(pinfo, tvb)
        if count >= MAX_PACKETS then
            truncated = true
            return
        end
        if not dumper then
            local ok, d = pcall(Dumper.new_for_current, path)
            if not ok or not d then
                err = "non riesco a scrivere " .. path .. ": " .. tostring(d)
                return
            end
            dumper = d
        end
        local ok = pcall(function() dumper:dump_current() end)
        if ok then count = count + 1 end
    end
    local ok_retap = pcall(retap_packets)
    pcall(function() listener:remove() end)
    if dumper then
        pcall(function() dumper:flush() end)
        pcall(function() dumper:close() end)
    end
    if err then return nil, err end
    if not ok_retap then return nil, "Non riesco a rileggere i pacchetti della cattura." end
    return count, nil, truncated
end

local function write_context(context_path, capture_path, count, truncated, selected, only_displayed)
    local json = string.format(
        '{"source":"wireshark","version":1,"wireshark":%s,"capture":%s,"name":%s,"filter":%s,"selected":%s,"count":%s,"truncated":%s,"only_displayed":%s,"written":%s}',
        jstr(get_version and get_version() or ""), jstr(capture_path), jstr("Cattura Wireshark"), jstr(current_filter()),
        selected and tostring(selected) or "null", jnum(count), jbool(truncated), jbool(only_displayed), jnum(os.time())
    )
    return write_file(context_path, json)
end

local function shell_quote(s)
    if is_windows() then
        return '"' .. tostring(s):gsub('"', '""') .. '"'
    end
    return "'" .. tostring(s):gsub("'", "'\\''") .. "'"
end

local function launch_agent(context_path)
    local agent = agent_path()
    if not agent then
        return false, "Wire Orchestrator Agent non è installato: esegui install.sh (macOS/Linux) o install.ps1 (Windows), oppure scrivi il percorso del programma in agent_path.txt nella cartella dei plugin Lua."
    end
    local args = " --context " .. shell_quote(context_path)
    local ok, err
    if is_windows() then
        ok, err = os.execute('start "" ' .. shell_quote(agent) .. args)
    elseif agent:match("%.app$") then
        ok, err = os.execute("open -n " .. shell_quote(agent) .. " --args" .. args .. " >/dev/null 2>&1 &")
    else
        ok, err = os.execute(shell_quote(agent) .. args .. " >/dev/null 2>&1 &")
    end
    if ok == nil or ok == false then
        return false, "Non riesco ad avviare l'agente: " .. tostring(err)
    end
    return true
end

local function notice(text)
    local w = TextWindow.new(MENU)
    w:set(text)
end

-- «Apri l'agente»: export, write the context, start the window.
local function open_agent(selected, only_displayed)
    local id = stamp()
    local capture_path = temp_dir() .. "wire-orchestrator-capture-" .. id .. ".pcapng"
    local context_path = temp_dir() .. "wire-orchestrator-context-" .. id .. ".json"
    local count, err, truncated = export_capture(capture_path, only_displayed)
    if not count then
        count = 0
        if err and not err:find("rileggere") then
            return false, err
        end
    end
    local written, werr = write_context(context_path, count > 0 and capture_path or "", count, truncated, selected, only_displayed)
    if not written then return false, werr end
    local launched, lerr = launch_agent(context_path)
    if not launched then return false, lerr end
    return true, count
end

local function actions_path()
    return temp_dir() .. "wire-orchestrator-actions.json"
end

local function unescape(s)
    return (s:gsub('\\"', '"'):gsub("\\\\", "\\"):gsub("\\n", "\n"))
end

-- The agent's actions file: filter, marks, goto, open.
local function read_actions()
    local text = read_file(actions_path())
    if not text then return nil end
    local a = {}
    local filter = text:match('"filter"%s*:%s*"((\\.|[^"])*)"')
    if filter then a.filter = unescape(filter) end
    a.marks = {}
    local block = text:match('"marks"%s*:%s*%[(.-)%]%s*,%s*"goto"')
    if block then
        for n, comment in block:gmatch('%[(%d+)%s*,%s*"((\\.|[^"])*)"%]') do
            a.marks[#a.marks + 1] = { tonumber(n), unescape(comment) }
        end
    end
    local goto_n = text:match('"goto"%s*:%s*(%d+)')
    if goto_n then a.goto_frame = tonumber(goto_n) end
    local open = text:match('"open"%s*:%s*"((\\.|[^"])*)"')
    if open then a.open = unescape(open) end
    return a
end

local function apply_filter_action(a)
    if a.filter == nil then return "il file delle azioni non contiene un filtro" end
    set_filter(a.filter)
    apply_filter()
    return "Filtro applicato: " .. (a.filter == "" and "(nessuno)" or a.filter)
end

local function highlight_marks_action(a)
    if not a.marks or #a.marks == 0 then
        pcall(set_color_filter_slot, 10, "")
        return "Nessun pacchetto segnato dall'agente."
    end
    local parts = {}
    for _, m in ipairs(a.marks) do
        parts[#parts + 1] = "frame.number == " .. tostring(m[1])
    end
    set_color_filter_slot(10, table.concat(parts, " || "))
    local lines = {}
    for _, m in ipairs(a.marks) do
        lines[#lines + 1] = tostring(m[1]) .. (m[2] ~= "" and ("  —  " .. m[2]) or "")
    end
    return "Evidenziati " .. tostring(#a.marks) .. " pacchetti segnati dall'agente (regola di colore 10):\n" .. table.concat(lines, "\n")
end

local function goto_action(a)
    if not a.goto_frame then return nil end
    -- Wireshark's Lua interface has no «go to packet»: the filter narrows the list to it.
    return "Pacchetto selezionato dall'agente: " .. tostring(a.goto_frame) .. " (per vederlo: Vai › Vai al pacchetto…)"
end

if gui_enabled() then
    register_menu(MENU .. "/Apri l'agente", function()
        local ok, err = open_agent(current_frame_number(), false)
        if not ok then notice(tostring(err)) end
    end, MENU_TOOLS_UNSORTED)

    register_menu(MENU .. "/Apri l'agente sui pacchetti mostrati", function()
        local ok, err = open_agent(current_frame_number(), true)
        if not ok then notice(tostring(err)) end
    end, MENU_TOOLS_UNSORTED)

    register_menu(MENU .. "/Applica le azioni dell'agente (filtro e segni)", function()
        local a = read_actions()
        if not a then
            notice("Nessuna azione dell'agente trovata.\n\nApri prima l'agente da Strumenti › " .. MENU .. " e chiedigli un'analisi.")
            return
        end
        local lines = {}
        lines[#lines + 1] = apply_filter_action(a)
        lines[#lines + 1] = highlight_marks_action(a)
        local g = goto_action(a)
        if g then lines[#lines + 1] = g end
        notice(table.concat(lines, "\n\n"))
    end, MENU_TOOLS_UNSORTED)

    register_menu(MENU .. "/Applica solo il filtro dell'agente", function()
        local a = read_actions()
        if not a then notice("Nessuna azione dell'agente trovata."); return end
        notice(apply_filter_action(a))
    end, MENU_TOOLS_UNSORTED)

    register_menu(MENU .. "/Evidenzia i pacchetti segnati", function()
        local a = read_actions()
        if not a then notice("Nessuna azione dell'agente trovata."); return end
        notice(highlight_marks_action(a))
    end, MENU_TOOLS_UNSORTED)

    register_menu(MENU .. "/Apri in Wireshark il file dell'agente", function()
        local a = read_actions()
        if not a or not a.open or a.open == "" then notice("L'agente non ha un file aperto."); return end
        local ok, err = pcall(open_capture_file, a.open, "")
        if not ok then notice("Non riesco ad aprire " .. a.open .. ": " .. tostring(err)) end
    end, MENU_TOOLS_UNSORTED)

    register_menu(MENU .. "/Informazioni", function()
        local agent = agent_path() or "non trovato (esegui install.sh / install.ps1)"
        notice(
            MENU .. " — ponte per Wireshark " .. VERSION .. "\n\n" ..
            "Agente: " .. agent .. "\n" ..
            "Plugin: " .. PLUGIN_DIR .. "\n" ..
            "Scambio: " .. temp_dir() .. "\n\n" ..
            "Apri l'agente: esporta la cattura aperta (tutti i pacchetti, o solo quelli mostrati) e apre la finestra dell'agente.\n" ..
            "Applica le azioni dell'agente: applica qui il filtro che l'agente ha scelto, evidenzia i pacchetti che ha segnato (regola di colore 10) e indica il pacchetto selezionato.\n\n" ..
            "Clic destro su un pacchetto › " .. MENU .. ": apre l'agente su quel pacchetto.\n\n" ..
            "Limite di Wireshark: la sua interfaccia Lua non può aggiungere un pannello alla finestra né applicare azioni da sola, per questo l'agente ha una finestra propria e le azioni si applicano da questo menu."
        )
    end, MENU_TOOLS_UNSORTED)

    pcall(function()
        register_packet_menu(MENU .. "/Chiedi all'agente su questo pacchetto", function(frame_number)
            local n = tonumber(tostring(frame_number.value or frame_number))
            local ok, err = open_agent(n, false)
            if not ok then notice(tostring(err)) end
        end, "frame.number")
    end)
end

-- A trace of the plugin having loaded in the GUI (for the installation check), only when asked:
-- WIRE_ORCHESTRATOR_TRACE=<file> writes the version, the time and where the agent is.
do
    local trace = os.getenv("WIRE_ORCHESTRATOR_TRACE")
    if trace and trace ~= "" then
        write_file(trace, string.format("wire_orchestrator.lua %s\nwireshark %s\ngui %s\nagent %s\nloaded %s\n",
            VERSION, tostring(get_version and get_version() or "?"), tostring(gui_enabled()), tostring(agent_path() or "non trovato"), os.date("%Y-%m-%d %H:%M:%S")))
    end
end

-- TShark test hook: `WIRE_ORCHESTRATOR_EXPORT=/tmp/out.pcapng WIRE_ORCHESTRATOR_CONTEXT=/tmp/ctx.json
-- tshark -r file -X lua_script:wire_orchestrator.lua -q` writes the capture through the same
-- export path (a Dumper fed by a tap, closed in `draw` at the end of the file), so the bridge
-- can be checked without the window. TShark's Lua has no `arg` table, hence the environment.
_G.wire_orchestrator_export = function(path, context_path)
    local count = 0
    local dumper = nil
    local done = false
    local listener = Listener.new("frame")
    listener.packet = function(pinfo, tvb)
        if not dumper then
            dumper = Dumper.new_for_current(path)
        end
        dumper:dump_current()
        count = count + 1
    end
    local function finish()
        if done then return end
        done = true
        if dumper then
            dumper:flush()
            dumper:close()
        end
        if context_path and context_path ~= "" then
            write_context(context_path, path, count, false, nil, false)
        end
    end
    listener.draw = finish
    listener.reset = finish
end

if not gui_enabled() then
    local export = os.getenv("WIRE_ORCHESTRATOR_EXPORT")
    if export and export ~= "" then
        _G.wire_orchestrator_export(export, os.getenv("WIRE_ORCHESTRATOR_CONTEXT"))
    end
end
