// WebKit on Linux sends no `pointerdown` for the first press after something was dragged, only
// `mousedown`. Menus and lists open on the former, so the first click on them did nothing.

let pressed = false

addEventListener("pointerdown", () => {
  pressed = true
}, true)

addEventListener("mousedown", (event) => {
  if (!pressed && event.isTrusted) {
    const { clientX, clientY, button, buttons, ctrlKey, shiftKey, altKey, metaKey } = event
    event.target?.dispatchEvent(
      new PointerEvent("pointerdown", {
        bubbles: true,
        cancelable: true,
        composed: true,
        pointerId: 1,
        pointerType: "mouse",
        isPrimary: true,
        ...{ clientX, clientY, button, buttons, ctrlKey, shiftKey, altKey, metaKey },
      }),
    )
  }
  pressed = false
}, true)
