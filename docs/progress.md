# Progress log

What changed in the work that is not released yet, for people who go on with it. `CHANGELOG.md` has what users notice.

## 2 January 2027: interface review

All of this is on the branch `claude/auto-release`. It is not merged, built by GitHub Actions or released. The review was on Linux only.

The branch also has the newest `main`. GitHub Actions builds only for `main` or when someone starts it, as `main` asked, and a push to `main` still makes the release. A pushed tag no longer starts a build, because the release makes its own tag.

| No. | Finding | State |
|---|---|---|
| 1 | Search (Ctrl+K) lost the text after a click in the preview, and Enter started a recording | Done |
| 2 | Settings dropped unsaved changes without a question | Done. Left: opening another profile in Settings still drops them |
| 3 | Sound levels vanished in small windows and with large text | Done |
| 4 | Buttons of the light theme turned white under the mouse | Done |
| 5 | Empty checkboxes and small coloured text were hard to see | Done |
| 6 | The first setup added no screen or camera | Done |
| 7 | It was unclear which layout goes live | Done with a label on each preview. Left: three places still have a switch for the layout |
| 8 | No status for each stream | Done |
| 9 | Settings is one long page | To do: sections, with the import from OBS Studio in sight |
| 10 | Title and schedule starts with the schedule, and the time has to be typed | To do: title first, a date and time picker |
| 11 | A selected source shows its position before its own settings | To do |
| 12 | Small questions cover the whole window and hide the previews | To do |
| 13 | Studio Mode never shows both scenes side by side | To do |
| 14 | "Add a source" has no icons or explanations | To do |
| 15 | Unusual words and missing units | Partly: the status bar is done. Left: "Turn", "Cut off", "Own change for this scene", ms and degrees |
| 16 | The same shortcut can be set twice without a warning | To do |
| 17 | Scenes and sources cannot be dragged into another order | To do |
| 18 | Record had no red circle, and the previews touched each other | Done |

Nothing is half done. Go on with 9, 10 and 11.

Not tested: Windows and macOS, a real screen capture and a real camera in the first setup, and streams to real accounts.
