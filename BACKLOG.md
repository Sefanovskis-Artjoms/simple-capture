# Feature backlog — functional vision

Ordered by implementation complexity (easiest → hardest), relative to the current codebase.  
`[x]` = done · `[ ]` = todo · `👉` = suggested next when you pick this track up.

Suggested build path: each step reuses the last (colour → fill → picker; transforms → rotation; polygon after circle/rect patterns).

## Drawing / annotation

- [x] Circle/ellipse shape (Paint-style corner oval; Ctrl → circle)
- [x] Ctrl while drawing: regular shape (square / 45° line / circle), snaps on key press
- [x] Line width selection (per-shape width; hit-test scales with width)
- 👉 [ ] Stroke colour — preset swatches (replace hardcoded red)
- [ ] Fill modes: none / stroke colour / preset colours  
       (filled shapes use solid hit-test; hollow stay stroke-only)
- [ ] Rotation while selected (drag handle; compose with move/resize)
- [ ] Colour picker (hex / HSLA / RGBA + presets already done)
- [ ] N-gon / multi-corner shape  
       - single click: draw with current corner count  
       - double click on tool: input field for corner count

## Settings (parallel track)

Lower risk than overlay interaction, but easy to underestimate if the preferences surface grows.

- [ ] Defaults for stroke width / colours / fill / N-gon corners
- [ ] Other settings UX (beyond current hotkeys + start-with-Windows)

## Notes

- Keep shapes in **desktop coordinates**; crop/composite only on `Ctrl+C`.
- Prefer extending `Shape` + palette over one-off special cases.
- Rotation and N-gon benefit from solid handle/hit-test helpers first (circle + width + colour).
