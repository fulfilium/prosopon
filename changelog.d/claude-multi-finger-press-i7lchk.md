# Changelog

- A button that acts when the finger leaves is pressed by any finger, also while other fingers are on the page. It looks pressed while a finger is on it.
- A held Enter presses a focused button once, also one that acts when the finger leaves. A page that dropped its repeats itself can delete that listener.
- On a page that hears keys, a button that a finger or a mouse gave the focus gets no ring when a key is typed, since Space goes to the page first. If the page takes no Space or Enter that is pressed then, the button has it and the ring comes back.
- A region gives its fingers: `Listener::Fingers` (`El::fingers`) sends a `Finger` with an id, a phase, a place in the region and a moment, and each finger that landed ends once, as `Lifted` or `Lost`. A script has the same from `fingers` in `press.ts`.
- Breaking: `On` and `Listener` have a variant for fingers. Code that matches them whole adds an arm for `Fingers`.
