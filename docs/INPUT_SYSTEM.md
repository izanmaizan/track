# Input

| Source | How | Needs |
| --- | --- | --- |
| Pointer drag | winit mouse events | nothing |
| Click pressure | `NSEvent.pressure` while clicking | Force Touch trackpad |
| Finger position | `NSTouch` through a local event monitor | TRACK focused |

**Pressure** exists only while the trackpad is clicked. Unknown pressure draws at full width; TRACK never invents a value.

**Finger drawing** maps the trackpad surface to an area with the same proportions, so a circle stays a circle, and freezes the cursor. One finger draws. A second finger cancels the stroke, because it means pan or zoom, and drawing resumes after all fingers lift. The cursor comes back when the mode is turned off, TRACK loses focus or text is being typed.

macOS has no public API for raw touches while another app is focused. Private APIs exist; TRACK does not use them.

**Space twice** is recognized when both presses fall within 0.4 s and no other key was pressed in the 0.8 s before, so two spaces while typing do not trigger it. Holding the second press for 0.4 s opens the area editor.

**Permissions:** drawing and the global shortcuts need none, and the overlay needs no screen recording. Recognizing Space in other apps needs Input Monitoring. TRACK only checks whether a key is Space and stores nothing.
