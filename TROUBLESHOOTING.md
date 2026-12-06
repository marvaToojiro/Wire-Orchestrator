# Troubleshooting

If your case is not here, open an issue with the Wireshark version, the operating system and
the agent you use. Do not attach captures with other people's data.

## The `wire` server does not appear in the session

- After `install` the session must be closed and reopened.
- `wire-orchestrator-agent connect <agent>` says where the program is, whether it finds
  `tshark`, and prints the line to register the server by hand.
- If you use the repository as a Claude Code plugin or as a Gemini CLI extension, the server
  is started with the name `wire-orchestrator-agent`: the program must be in the `PATH`.
  With `install <agent>` this is not needed, because it registers the full path.

## «tshark not found»

The tools read captures with Wireshark's `tshark`. Install Wireshark, or give the path in
Preferences › Assistant › Wireshark.

## Ubuntu: «You don't have permission to read the file»

Ubuntu confines `tshark` with an AppArmor profile that lets it read only the temporary
folders. The program notices and reads the capture from a private copy in `/tmp` (a folder
only your user can access): you do not have to do anything. If you use `tshark` by hand, copy
the file to `/tmp` first.

## The panel does not appear in Wireshark

- The plugin must be built with the headers of the same Wireshark series you use (5.0 or
  4.6): a plugin of another series is ignored.
- Check the folder: `~/.local/lib/wireshark/plugins/5-0/ui` for 5.0, `…/4-6/epan` for 4.6.
  In Wireshark: Help › About Wireshark › Plugins.
- If you see the command line at the bottom but not the panel, the panel is closed: click the
  star on the right of the command line. It also opens with ⌘J / Ctrl+J and from the Wire
  Orchestrator Agent menu.

## The panel appears for a moment and then disappears

The panel was closed and Wireshark remembers it from one start to the next. To reopen it
click the star on the right of the command line at the bottom (it is coloured when the panel
is closed); Cmd+J (Ctrl+J on Linux and Windows) and the Wire Orchestrator Agent menu work too.
Since that button exists the closed panel no longer flashes at start, and only you can close
it: if Wireshark hides it on its own, it comes back by itself.

## macOS: after reinstalling the plugin Wireshark does not open

It happened when reinstalling the plugin with Wireshark open, up to 1.0.1: the new files were
written over the old ones and macOS closed Wireshark at start («Code Signature Invalid» in
the crash report). Remedy: `./install.sh --remove`, then `./install.sh` again. Today's script
removes the old files before copying the new ones.

## A model server of your own does not answer

- In Preferences › Assistant press «Check» on the agent's card: the message says whether the
  service answers and how many models it lists.
- The address must be that of an OpenAI-compatible service (it usually ends with `/v1`);
  «Check» completes it by itself when it can.
- A server started after the settings were opened is found by reopening them.

## A filter or a tool asks for confirmation every time

That is the «Ask» permission. It is changed from the chat composer or in Preferences ›
Assistant › Permissions; «Always allow» applies to the single tool.

## The agent reports «[hidden]»

That is the hiding of secrets: passwords, tokens and cookies do not reach the model. It is
not an error.

## The panel is in the wrong language

The panel follows the language Wireshark runs in (Italian or English; English for any other
language). To choose it yourself: Preferences › Assistant › Assistant controls › Language.
The texts already drawn change at the next start of Wireshark. The agent always answers in
the language you write in.
