// A finger as a mouse. One finger: tap is a click, drag draws the selection
// box, a long press is a right click. Two fingers: drag moves the map, pinch
// zooms. The game only ever sees a mouse.

const LONG_PRESS_MS = 420;
const SLOP = 10;

export function touchAsMouse(canvas) {
  const fingers = new Map();
  let pressed = false; // the made-up left button is down
  let timer = 0;
  let two = null; // { x, y, span } of the last two-finger position

  const send = (type, x, y, button, buttons) => canvas.dispatchEvent(new PointerEvent(type, {
    bubbles: true, cancelable: true, pointerId: 1, pointerType: 'mouse', isPrimary: true,
    clientX: x, clientY: y, button, buttons,
  }));
  const wheel = (x, y, deltaY) => canvas.dispatchEvent(new WheelEvent('wheel', {
    bubbles: true, cancelable: true, clientX: x, clientY: y, deltaY, deltaMode: 0,
  }));
  const hold = (key, down) => canvas.dispatchEvent(new KeyboardEvent(down ? 'keydown' : 'keyup', {
    bubbles: true, cancelable: true, key, code: key,
  }));
  const middle = () => {
    const [a, b] = [...fingers.values()];
    return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, span: Math.hypot(a.x - b.x, a.y - b.y) };
  };
  let held = new Set();
  const pan = (dx, dy) => {
    const want = new Set();
    if (dx > 2) want.add('ArrowLeft');
    if (dx < -2) want.add('ArrowRight');
    if (dy > 2) want.add('ArrowUp');
    if (dy < -2) want.add('ArrowDown');
    for (const key of held) if (!want.has(key)) hold(key, false);
    for (const key of want) if (!held.has(key)) hold(key, true);
    held = want;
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
    clearTimeout(timer);
    if (fingers.size === 1) {
      send('pointermove', finger.x, finger.y, -1, 0);
      // When a picture takes long, the timer comes before a lift that has long
      // happened. Let what is waiting come in first, then see.
      timer = setTimeout(() => requestAnimationFrame(() => {
        timer = setTimeout(() => {
          if (fingers.get(e.pointerId) !== finger || finger.done || pressed) return;
          finger.done = true;
          send('pointerdown', finger.x, finger.y, 2, 2);
          requestAnimationFrame(() => requestAnimationFrame(() => send('pointerup', finger.x, finger.y, 2, 0)));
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
    finger.x = e.clientX;
    finger.y = e.clientY;
    if (fingers.size === 2 && two) {
      const now = middle();
      pan(now.x - two.x, now.y - two.y);
      if (Math.abs(now.span - two.span) > 12) {
        wheel(now.x, now.y, now.span > two.span ? -100 : 100);
        two.span = now.span;
      }
      two.x = now.x;
      two.y = now.y;
      return;
    }
    if (finger.done) return;
    if (!pressed && Math.hypot(finger.x - finger.x0, finger.y - finger.y0) > SLOP) {
      clearTimeout(timer);
      pressed = true;
      send('pointermove', finger.x0, finger.y0, -1, 0);
      send('pointerdown', finger.x0, finger.y0, 0, 1);
    }
    if (pressed) send('pointermove', finger.x, finger.y, -1, 1);
  }, { capture: true });

  const lift = (e) => {
    if (!take(e)) return;
    const finger = fingers.get(e.pointerId);
    fingers.delete(e.pointerId);
    clearTimeout(timer);
    if (fingers.size < 2) {
      pan(0, 0);
      two = null;
    }
    if (!finger || finger.done) return;
    if (!pressed) send('pointerdown', finger.x, finger.y, 0, 1);
    pressed = false;
    // The game reads the button once a picture. A press and a release within
    // one picture would be lost, so let a whole picture pass in between.
    const { x, y } = finger;
    requestAnimationFrame(() => requestAnimationFrame(() => send('pointerup', x, y, 0, 0)));
  };
  canvas.addEventListener('pointerup', lift, { capture: true });
  canvas.addEventListener('pointercancel', lift, { capture: true });
}
