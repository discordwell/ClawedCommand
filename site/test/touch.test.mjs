// node --test site/test/*.mjs
import assert from 'node:assert/strict';
import test from 'node:test';

class PointerEvent extends Event {
  constructor(type, init) {
    super(type, init);
    for (const key of ['pointerId', 'pointerType', 'clientX', 'clientY', 'button', 'buttons']) {
      Object.defineProperty(this, key, { value: init[key] });
    }
  }

  getCoalescedEvents() { return []; } // as for every event a script makes
}
globalThis.PointerEvent = PointerEvent;
const pictures = [];
globalThis.requestAnimationFrame = (next) => pictures.push(next);

const { touchAsMouse } = await import('../play/touch.js');

// Regression: the box that picks units could not be drawn with a finger. winit reads a move from
// the events put together in it, and the made-up moves had none.
test('a drag with one finger is a drag of the mouse, from where the finger began', () => {
  const canvas = new EventTarget();
  touchAsMouse(canvas, { place: () => 0, grip() {}, openField() {} });
  const seen = [];
  for (const type of ['pointerdown', 'pointermove', 'pointerup']) {
    canvas.addEventListener(type, (e) => {
      const where = type === 'pointermove' ? e.getCoalescedEvents() : [e];
      for (const at of where) seen.push(`${type} ${at.clientX},${at.clientY}`);
    });
  }
  const finger = (type, x, y) => canvas.dispatchEvent(new PointerEvent(type, {
    pointerId: 7, pointerType: 'touch', clientX: x, clientY: y, button: 0, buttons: 1, cancelable: true,
  }));
  finger('pointerdown', 100, 100);
  for (const x of [130, 160, 200]) finger('pointermove', x, 150);
  finger('pointerup', 200, 150);
  while (pictures.length) pictures.shift()();
  assert.deepEqual(seen, [
    'pointermove 100,100', 'pointermove 100,100', 'pointerdown 100,100',
    'pointermove 160,150', 'pointermove 200,150', 'pointermove 200,150', 'pointerup 200,150',
  ]);
});
