// Typing on a phone. Only a real field of the page brings up its keyboard, and
// on an iPhone only when it gets the focus inside the touch itself. So a touch
// on the game's "Tell them" comes here: a field at the top, where no keyboard
// covers it, with the sentences one could say now as buttons under it. What is
// typed goes to the game's own line (crates/cc_client/src/ui/command_line.rs).

const form = document.getElementById('tell');
const field = form.querySelector('input');
const ideas = document.getElementById('ideas');
const canvas = document.getElementById('game-canvas');

let seenOpen = false; // the game has opened its line for this field
let waited = 0; // pictures drawn without that
let shown = '';

/** Call it inside the touch. */
export function openField() {
  if (form.hidden) {
    // Some browsers make the page smaller for the keyboard. The game would lay
    // itself out anew for a strip of a window.
    canvas.style.height = `${canvas.clientHeight}px`;
    field.value = '';
    shown = '';
    ideas.replaceChildren();
    form.hidden = false;
    seenOpen = false;
    waited = 0;
    window.cc.cc_field_open();
    requestAnimationFrame(follow);
  }
  field.focus({ preventScroll: true });
}

function hide() {
  if (form.hidden) return;
  form.hidden = true;
  field.blur();
  canvas.style.height = '';
  canvas.focus({ preventScroll: true });
  scrollTo(0, 0);
}

function close() {
  window.cc.cc_field_close();
  hide();
}

function send(text) {
  if (!text.trim()) return close();
  window.cc.cc_field_send(text);
  hide();
}

/** Show what the game suggests, and go when it closes its line. */
function follow() {
  if (form.hidden) return;
  if (window.cc.cc_line_open()) {
    seenOpen = true;
    const now = window.cc.cc_line_ideas();
    if (now.join('\n') !== shown) {
      shown = now.join('\n');
      ideas.replaceChildren(...now.map((idea) => {
        const button = document.createElement('button');
        button.type = 'button';
        button.textContent = idea;
        button.onclick = () => send(idea);
        return button;
      }));
    }
  } else if (seenOpen || ++waited > 20) {
    hide();
    return;
  }
  requestAnimationFrame(follow);
}

form.addEventListener('submit', (e) => {
  e.preventDefault();
  send(field.value);
});
field.addEventListener('input', () => window.cc.cc_field_text(field.value));
document.getElementById('tell-close').onclick = close;
// Who puts the keyboard away with nothing written wants the field gone too. A
// button of the field takes the focus first: give its click time to come.
field.addEventListener('blur', () => setTimeout(() => {
  if (!form.hidden && document.activeElement !== field && !field.value.trim()) close();
}, 300));
