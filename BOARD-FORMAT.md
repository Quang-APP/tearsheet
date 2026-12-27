# Reference boards (`.refboard`), version 1

How the reference library hands a board to Smock. The library writes these files; Smock only reads them.
A sample with every case: `bang-mau/Boards/mau.refboard`.

## The file

UTF-8 JSON, one file per board. It normally lives in `Pictures/Tearsheet/Boards/`, next to the pictures, but may be anywhere.

| Field | Meaning |
| --- | --- |
| `format` | always `"refboard"` |
| `version` | `1`. A higher number: refuse with a plain message |
| `id` | stays the same when the board is renamed or its file moves |
| `name` | what to show as the title |
| `changed` | UTC time of the last change |
| `items` | the pictures, **back to front** |

Each item:

| Field | Meaning | If absent |
| --- | --- | --- |
| `id` | the picture's id in the library; the same picture may be on a board twice | |
| `file` | path relative to the folder of the `.refboard` file, always with `/`; an absolute path is allowed | |
| `width`, `height` | size of the picture in pixels, upright (after its EXIF turn). Lets you lay out before decoding | |
| `x`, `y` | **centre** of the picture on the board, y down, in board units (about one screen point at 100%) | |
| `w` | shown width in board units. Shown height = `w` × (cropped height ÷ cropped width) | |
| `turn` | degrees clockwise about the centre | 0 |
| `flip` | mirrored left to right (applied before `turn`) | false |
| `gray` | shown without colour | false |
| `crop` | `[left, top, right, bottom]` in 0..1 of the upright, unflipped picture | all of it |
| `title`, `artist`, `source`, `seconds` | words to show, the web page it came from, the second in a video | |

Leave fields you don't know alone. Pictures are JPEG (mind EXIF orientation), PNG, WebP or GIF (first frame).
A picture whose file is gone: keep its place with a quiet placeholder and its title.

## Opening a board from the library

`smock --board /full/path/name.refboard`

- Smock isn't running: start, home screen or last state, with the board waiting; it shows as soon as a picture is open.
- Smock is running: the new process hands the path to the running window, brings it to the front and ends.

The library offers "Open in Smock" when `smock --version` prints 0.2.0 or higher, so the first Smock with this should be 0.2.0.
Places it looks: `$PATH`, `~/.local/bin/smock`; on Windows `%LOCALAPPDATA%\Programs\Smock\smock.exe`.

## While it is open

The library saves by writing a new file and renaming it over the old one. Look at the file's time now and then (each second is
plenty, or when the window gets the focus) and take the new content over smoothly: pictures were added, moved or removed.

## What the person was promised for the panel

Beside the painting and never exported; zoom, flip left-right, black and white, picking a colour from a picture; a grid was mentioned.
The Smock file remembers its board (path and id) and shows it again the next day. "Place as faint layer" puts a picture under
the painting for tracing, also never exported.
