// A finger as a mouse. One finger: tap is a click (and the game takes it for an
// order where it hits none of one's own), drag draws the selection box, a long
// press is a right click. Two fingers hold the map: it goes where
// they go, and spreads with them. For the rest the game only ever sees a mouse.
// On its buttons a long press is a click too, the button to talk is down as
// long as the finger is, a screen that is higher than the window scrolls, and
// so does a row that is wider than its place.

// Long, because a tap does nearly all of it: a slow start of a drag must not count as one.
const LONG_PRESS_MS = 600;
const SLOP = 10;

// What the game has under a finger, as it says with cc_place (crates/cc_client/src/web.rs).
const MAP = 0;
const HELD = 2;
const FIELD = 3;
const SCROLL = 4;
const ROW = 5;

/**
 * place(x, y): what is there. grip(x, y, dx, dy, spread): two fingers moved.
 * openField(): called inside the touch that wants to type.
 */
export function touchAsMouse(canvas, { place, grip, openField }) {
  const fingers = new Map();
  let pressed = false; // the made-up left button is down
  let timer = 0;
  let two = null; // { x, y, span } of the last two-finger position
  let touches = 0; // so many so far

  const send = (type, x, y, button, buttons) => {
    const made = new PointerEvent(type, {
      bubbles: true, cancelable: true, pointerId: 1, pointerType: 'mouse', isPrimary: true,
      clientX: x, clientY: y, button, buttons,
    });
    // winit reads a move from the events the browser has put together in it. In a made-up one
    // there are none, and the pointer stood still.
    made.getCoalescedEvents = () => [made];
    canvas.dispatchEvent(made);
  };
  // The game reads the pointer once a picture: let a whole one pass in between.
  const later = (then) => requestAnimationFrame(() => requestAnimationFrame(then));
  // A lifted finger points at nothing. Left where it was, the pointer would rest
  // on a button for good, and the button would look chosen.
  const leave = (x, y, since = touches) => later(() => { if (since === touches) send('pointerout', x, y, -1, 0); });
  const wheel = (x, y, deltaX, deltaY) => canvas.dispatchEvent(new WheelEvent('wheel', {
    bubbles: true, cancelable: true, clientX: x, clientY: y, deltaX, deltaY, deltaMode: 0,
  }));
  const middle = () => {
    const [a, b] = [...fingers.values()];
    return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, span: Math.hypot(a.x - b.x, a.y - b.y) };
  };
  const take = (e) => {
    if (e.pointerType !== 'touch') return false;
    e.preventDefault();
    e.stopImmediatePropagation();
    return true;
  };

  canvas.addEventListener('pointerdown', (e) => {
    if (!take(e)) return;
    const finger = { x: e.clientX, y: e.clientY, x0: e.clientX, y0: e.clientY, done: false };
    fingers.set(e.pointerId, finger);
    touches++;
    clearTimeout(timer);
    if (fingers.size === 1) {
      const on = place(finger.x, finger.y);
      if (on === FIELD) {
        finger.done = true; // `touchend` below
        return;
      }
      send('pointermove', finger.x, finger.y, -1, 0);
      if (on === HELD) {
        pressed = true;
        send('pointerdown', finger.x, finger.y, 0, 1);
      }
      finger.scrolls = on === SCROLL || on === ROW;
      finger.aside = on === ROW;
      if (on !== MAP) return;
      // When a picture takes long, the timer comes before a lift that has long
      // happened. Let what is waiting come in first, then see.
      timer = setTimeout(() => requestAnimationFrame(() => {
        timer = setTimeout(() => {
          if (fingers.get(e.pointerId) !== finger || finger.done || pressed) return;
          finger.done = true;
          send('pointerdown', finger.x, finger.y, 2, 2);
          later(() => send('pointerup', finger.x, finger.y, 2, 0));
        }, 0);
      }), LONG_PRESS_MS);
    } else if (fingers.size === 2) {
      for (const f of fingers.values()) f.done = true;
      if (pressed) {
        pressed = false;
        send('pointerup', finger.x, finger.y, 0, 0);
      }
      two = middle();
    }
  }, { capture: true });

  canvas.addEventListener('pointermove', (e) => {
    if (!take(e)) return;
    const finger = fingers.get(e.pointerId);
    if (!finger) return;
    const before = { x: finger.x, y: finger.y };
    finger.x = e.clientX;
    finger.y = e.clientY;
    if (fingers.size === 2 && two) {
      const now = middle();
      grip(now.x, now.y, now.x - two.x, now.y - two.y, now.span / Math.max(two.span, 1));
      two = now;
      return;
    }
    if (finger.scrolls) {
      const moved = finger.aside ? finger.x - finger.x0 : finger.y - finger.y0;
      if (!finger.done && Math.abs(moved) <= SLOP) return;
      const from = finger.done ? before : { x: finger.x0, y: finger.y0 };
      if (finger.aside) wheel(finger.x, finger.y, from.x - finger.x, 0);
      else wheel(finger.x, finger.y, 0, from.y - finger.y);
      finger.done = true;
      return;
    }
    if (finger.done) return;
    if (!pressed && Math.hypot(finger.x - finger.x0, finger.y - finger.y0) > SLOP) {
      clearTimeout(timer);
      pressed = true;
      send('pointermove', finger.x0, finger.y0, -1, 0);
      send('pointerdown', finger.x0, finger.y0, 0, 1);
      // The game sees the pointer once a picture, and the box begins where it is then.
      return;
    }
    if (pressed) send('pointermove', finger.x, finger.y, -1, 1);
  }, { capture: true });

  const lift = (e) => {
    if (!take(e)) return;
    const finger = fingers.get(e.pointerId);
    fingers.delete(e.pointerId);
    clearTimeout(timer);
    if (fingers.size < 2) two = null;
    if (!finger) return;
    const { x, y } = finger;
    const mine = touches;
    if (finger.done) {
      leave(x, y);
      return;
    }
    send(pressed ? 'pointermove' : 'pointerdown', finger.x, finger.y, pressed ? -1 : 0, 1);
    pressed = false;
    // A press and a release within one picture would be lost.
    later(() => {
      send('pointerup', x, y, 0, 0);
      leave(x, y, mine);
    });
  };
  // A phone shows its keyboard for a focus given in here and not a moment later.
  let wantsField = false;
  canvas.addEventListener('touchstart', (e) => {
    const at = e.touches[0];
    wantsField = e.touches.length === 1 && place(at.clientX, at.clientY) === FIELD;
  }, { capture: true, passive: true });
  canvas.addEventListener('touchend', (e) => {
    const at = e.changedTouches[0];
    if (!wantsField || place(at.clientX, at.clientY) !== FIELD) return;
    wantsField = false;
    e.preventDefault(); // No click after it, which would take the focus back.
    openField();
  }, { capture: true, passive: false });
  canvas.addEventListener('pointerup', lift, { capture: true });
  canvas.addEventListener('pointercancel', lift, { capture: true });
}
