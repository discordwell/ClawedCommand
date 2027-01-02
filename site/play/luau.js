// Lua for the scripts in the game. luau.wasm is Luau with the rules for scripts around it
// (crates/cc_lua, made by tools/build_luau.sh). This file fetches it when the first script wants to run,
// and carries the bytes between it and the game.

/** Memory that a script took stays taken. Above this the machine is started anew after the run. */
const PLENTY = 24 << 20;

/**
 * Start the machine. `call(function, arguments)` has the game carry out a function of `ctx`.
 * @returns {Promise<{run(job: Uint8Array): Uint8Array}>}
 */
export async function open(call) {
  const program = await WebAssembly.compileStreaming(fetch(new URL('luau.wasm', import.meta.url)));
  let machine = start(program, call);
  return {
    run(job) {
      machine ??= start(program, call);
      const { memory, luau_room: room, luau_run: run } = machine;
      try {
        const at = room(job.length);
        new Uint8Array(memory.buffer).set(job, at);
        const outcome = run();
        const length = new DataView(memory.buffer).getUint32(outcome, true);
        const bytes = new Uint8Array(memory.buffer).slice(outcome + 4, outcome + 4 + length);
        if (memory.buffer.byteLength > PLENTY) machine = null;
        return bytes;
      } catch (e) {
        // It fell over, like when a script is nested deeper than the browser can follow. What is left of it
        // is good for nothing.
        machine = null;
        throw new Error(`the script broke Lua: ${e.message}`);
      }
    },
  };
}

function start(program, call) {
  let memory;
  const view = () => new DataView(memory.buffer);
  const known = {
    game_call(fn, at, length) {
      const answer = call(fn, new Uint8Array(memory.buffer, at, length));
      const place = exports.luau_room(answer.length - 1);
      new Uint8Array(memory.buffer).set(answer.subarray(1), place);
      return answer[0];
    },
    clock_time_get(_clock, _precision, at) {
      view().setBigUint64(at, BigInt(Math.round(performance.now() * 1e6)), true);
      return 0;
    },
    environ_sizes_get(count, size) {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return 0;
    },
    // `print` has nowhere to go here.
    fd_write(_file, pieces, count, written) {
      let length = 0;
      for (let i = 0; i < count; i++) length += view().getUint32(pieces + 8 * i + 4, true);
      view().setUint32(written, length, true);
      return 0;
    },
    proc_exit(code) {
      throw new Error(`exit ${code}`);
    },
  };
  // What else a C library asks of a system is not there: no files, no surroundings.
  const imports = {};
  for (const { module, name } of WebAssembly.Module.imports(program)) {
    (imports[module] ??= {})[name] = known[name] ?? (() => 0);
  }
  const { exports } = new WebAssembly.Instance(program, imports);
  memory = exports.memory;
  exports._initialize?.();
  return exports;
}
