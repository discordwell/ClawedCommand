// The text of a lieutenant, to read and to change, over the game. The game says
// which (crates/cc_client/src/ui/lieutenants) and tries out what was written: a
// mistake is said with its line, and the old text stays.

const form = document.getElementById('script');
const name = form.querySelector('input');
const text = form.querySelector('textarea');
const wrong = form.querySelector('[role=alert]');
const dismiss = document.getElementById('script-dismiss');
const canvas = document.getElementById('game-canvas');

let fresh = false;

/** Show a text. `script`: what `cc_script` gives. */
export function openScript(script) {
  const { name: who, text: lua, wrong: why } = JSON.parse(script);
  fresh = !who;
  name.value = who;
  name.readOnly = !fresh;
  dismiss.hidden = fresh;
  text.value = lua;
  text.scrollTop = 0;
  wrong.textContent = '';
  form.hidden = false;
  text.setSelectionRange(0, 0);
  if (fresh) name.focus();
  else text.focus({ preventScroll: true });
  if (why) show(why);
}

function close() {
  form.hidden = true;
  canvas.focus({ preventScroll: true });
  scrollTo(0, 0);
}

/** Put the mark into the line that is wrong. */
function show(why) {
  wrong.textContent = why;
  const line = Number(/^line (\d+)/.exec(why)?.[1]);
  if (!line) return;
  const lines = text.value.split('\n');
  const from = lines.slice(0, line - 1).join('\n').length + (line > 1 ? 1 : 0);
  text.focus({ preventScroll: true });
  text.setSelectionRange(from, from + (lines[line - 1]?.length ?? 0));
  text.scrollTop = (line - 3) * parseFloat(getComputedStyle(text).lineHeight);
}

function keep() {
  window.cc.cc_script_keep(name.value, text.value, fresh);
  requestAnimationFrame(function look() {
    if (form.hidden) return;
    const why = window.cc.cc_script_kept();
    if (why === undefined) requestAnimationFrame(look);
    else if (why) show(why);
    else close();
  });
}

form.addEventListener('submit', (e) => {
  e.preventDefault();
  keep();
});
form.querySelector('[type=button]:not(#script-dismiss)').onclick = close;
// Who has no text goes.
dismiss.onclick = () => {
  text.value = '';
  keep();
};
form.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') close();
  else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) keep();
  else if (e.key === 'Tab' && e.target === text && !e.shiftKey) {
    e.preventDefault();
    text.setRangeText('  ', text.selectionStart, text.selectionEnd, 'end');
  }
});
