// The cat on the title. It lives on a ledge (the letters), hunts the light that
// the pointer is, and keeps itself busy when nothing moves. Drawn with a few
// strokes each picture; no picture files, so it is there before anything else.
//
//   const cat = new Cat();
//   cat.ledge = { left, right, y };   where it may walk, in pixels of its canvas
//   cat.light = { x, y } or null;     what it hunts
//   cat.step(seconds); cat.draw(context);
//
// In here x goes forwards (the cat looks to the right, `side` mirrors it), y goes
// down and 0 is the ground under its feet.

const FUR = '#e8923c';
const FUR_FAR = '#b9692a';
const STRIPE = '#a9541f';
const CREAM = '#f7e2c0';
const LINE = '#170d08';
const PINK = '#f2a59a';
const TAU = Math.PI * 2;

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
const mix = (a, b, t) => a + (b - a) * t;
const between = (lo, hi) => lo + Math.random() * (hi - lo);

// A pose: where hip, chest and head are, the near front and hind foot, how the
// tail is held (angle at its root, curl along it), how far the eyes are open.
const POSES = {
  stand: { hx: -15, hy: -23, cx: 12, cy: -24, x: 24, y: -37, fx: 14, fy: 0, rx: -16, ry: 0, tail: -2.2, curl: 0.5, eyes: 1, lean: 0 },
  sit: { hx: -9, hy: -12, cx: 4, cy: -25, x: 9, y: -43, fx: 11, fy: 0, rx: 2, ry: 0, tail: -3.05, curl: -0.2, eyes: 1, lean: 0 },
  crouch: { hx: -17, hy: -17, cx: 11, cy: -12, x: 24, y: -18, fx: 21, fy: 0, rx: -13, ry: 0, tail: -2.9, curl: -0.1, eyes: 1.15, lean: 0 },
  leap: { hx: -17, hy: -20, cx: 14, cy: -25, x: 28, y: -33, fx: 39, fy: -17, rx: -37, ry: -10, tail: -2.9, curl: 0.15, eyes: 1.2, lean: 0 },
  reach: { hx: -7, hy: -15, cx: 3, cy: -34, x: 8, y: -52, fx: 15, fy: -50, rx: -3, ry: 0, tail: -3.0, curl: -0.1, eyes: 1.2, lean: 0 },
  wash: { hx: -9, hy: -12, cx: 4, cy: -25, x: 11, y: -38, fx: 17, fy: -33, rx: 2, ry: 0, tail: -3.05, curl: -0.25, eyes: 0, lean: 0.35 },
  peer: { hx: -11, hy: -17, cx: 11, cy: -15, x: 23, y: -17, fx: 19, fy: 0, rx: -9, ry: 0, tail: -2.0, curl: 0.5, eyes: 1.1, lean: 0.5 },
  sleep: { hx: -10, hy: -10, cx: 9, cy: -9, x: 20, y: -13, fx: 15, fy: 0, rx: -5, ry: 0, tail: -3.1, curl: 0.05, eyes: 0, lean: 0.25 },
};

export class Cat {
  ledge = { left: 0, right: 300, y: 100 };
  light = null;
  x = 0;
  lift = 0; // height over the ledge
  side = 1;
  speed = 0;
  state = 'hidden';
  age = 0; // seconds in this state
  clock = 0;
  length = 1; // seconds this state lasts
  pose = { ...POSES.stand };
  step_ = 0; // of the walk, 0 to 1
  gaze = { x: 0.6, y: 0 };
  blink = 3;
  quiet = 0; // seconds without a light
  hearts = [];
  still = false; // for who wants nothing to move

  /** Come up from behind the ledge. */
  enter(x) {
    this.x = x;
    this.side = 1;
    this.jump(x + 30, 46, -60);
  }

  go(state, length = 1) {
    this.state = state;
    this.age = 0;
    this.length = length;
  }

  jump(to, height, from = this.lift) {
    const { left, right } = this.ledge;
    this.flight = { x0: this.x, x1: clamp(to, left, right), from, height };
    this.side = to >= this.x ? 1 : -1;
    this.go('leap', 0.34 + height / 260);
  }

  step(dt) {
    dt = Math.min(dt, 0.15);
    this.clock += dt;
    this.age += dt;
    const { left, right, y } = this.ledge;
    const light = this.light;
    this.quiet = light ? 0 : this.quiet + dt;
    const dx = light ? light.x - this.x : 0;
    const up = light ? y - light.y : 0; // the light's height over the ledge
    const over = this.age >= this.length;

    let want = POSES.sit;
    let pace = 0;
    switch (this.state) {
      case 'hidden':
        return;
      case 'leap': {
        const t = clamp(this.age / this.length, 0, 1);
        const f = this.flight;
        this.x = mix(f.x0, f.x1, t);
        this.lift = mix(f.from, 0, t * t) + 4 * f.height * t * (1 - t);
        want = t < 0.75 ? POSES.leap : POSES.crouch;
        this.tilt = mix(-0.5, 0.45, t);
        if (over) {
          this.lift = 0;
          this.go('land', 0.25);
        }
        break;
      }
      case 'land':
        want = POSES.crouch;
        if (over) this.go(light ? 'watch' : 'sit', between(0.3, 0.8));
        break;
      case 'run': {
        want = POSES.stand;
        const goal = clamp(light ? light.x - Math.sign(dx) * 30 : this.goal, left, right);
        const way = goal - this.x;
        this.side = way >= 0 ? 1 : -1;
        pace = clamp(Math.abs(way) * 4, 30, light ? 250 : 62);
        if (Math.abs(way) < 4) {
          pace = 0;
          this.go(light ? 'watch' : 'sit', light ? between(0.1, 0.4) : between(1.5, 4));
        }
        break;
      }
      case 'watch': {
        // It has seen the light: look, creep closer, or get ready.
        want = up < 0 ? POSES.peer : up > 70 ? POSES.sit : POSES.stand;
        if (!light) this.go('sit', between(0.6, 1.5));
        else if (Math.abs(dx) > 8) this.side = Math.sign(dx);
        if (light && over) {
          const reach = clamp(light.x, left - 10, right + 10) === light.x && up > -4 && up < 118;
          if (Math.abs(dx) > 92) this.go('run');
          else if (reach && up > 48 && Math.abs(dx) < 24) this.go('reach', between(0.5, 0.9));
          else if (reach) this.go('crouch', between(0.45, 0.95));
          else if (Math.abs(dx) > 40 && clamp(light.x, left, right) !== this.x) this.go('run');
          else this.go('watch', between(0.2, 0.6));
        }
        break;
      }
      case 'crouch':
        want = POSES.crouch;
        if (light && Math.abs(dx) > 8) this.side = Math.sign(dx);
        if (!light) this.go('sit', 1);
        else if (over) this.jump(light.x - Math.sign(dx) * 12, clamp(up + 4, 16, 92));
        break;
      case 'reach':
        want = POSES.reach;
        if (over || !light) this.go('watch', 0.25);
        break;
      case 'wash':
        want = POSES.wash;
        if (light && this.age > 0.3) this.go('watch', 0.2);
        else if (over) this.go('sit', between(1.5, 4));
        break;
      case 'purr':
        if (this.age % 0.7 < dt) this.hearts.push({ x: this.x + between(-8, 12), y: 58, age: 0 });
        if (!this.petted()) this.go('watch', 0.8);
        break;
      case 'sleep':
        want = POSES.sleep;
        if (light) this.go('watch', 0.7);
        break;
      default: // sit
        if (light && this.age > 0.25) this.go('watch', 0.15);
        else if (over) this.idle();
    }
    if (light && this.petted() && ['watch', 'sit', 'crouch', 'reach'].includes(this.state)) {
      this.rubbed = (this.rubbed ?? 0) + dt;
      if (this.rubbed > 0.9) this.go('purr');
    } else {
      this.rubbed = 0;
    }

    this.speed = mix(this.speed, pace, 1 - Math.exp(-dt * 9));
    if (this.state !== 'leap') {
      this.x = clamp(this.x + this.side * this.speed * dt, left, right);
      this.lift = 0;
      this.tilt = mix(this.tilt ?? 0, 0, 1 - Math.exp(-dt * 16));
    }
    this.step_ = (this.step_ + (this.speed * dt) / (this.speed > 110 ? 62 : 34)) % 1;

    const quick = 1 - Math.exp(-dt * (this.state === 'leap' || this.state === 'reach' ? 22 : 11));
    for (const key in want) this.pose[key] = mix(this.pose[key], want[key], quick);

    this.blink -= dt;
    if (this.blink < -0.13) this.blink = between(1.4, 5);

    // Where it looks: at the light, else ahead, now and then at whoever is there.
    const at = light
      ? { x: clamp((dx * this.side) / 90, -1, 1), y: clamp((light.y - (y - this.lift - 40)) / 90, -1, 1) }
      : { x: Math.sin(this.clock * 0.5) > 0.2 ? 0 : 0.7, y: 0 };
    const turn = 1 - Math.exp(-dt * 10);
    this.gaze.x = mix(this.gaze.x, at.x, turn);
    this.gaze.y = mix(this.gaze.y, at.y, turn);

    for (const heart of this.hearts) heart.age += dt;
    this.hearts = this.hearts.filter((heart) => heart.age < 1.3);
  }

  /** The light rests on the cat. */
  petted() {
    return Boolean(this.light) && Math.abs(this.light.x - this.x - this.side * 4) < 17
      && Math.abs(this.ledge.y - this.light.y - 34) < 22;
  }

  idle() {
    const { left, right } = this.ledge;
    if (this.quiet > 25) {
      this.go('sleep', Infinity);
      return;
    }
    const dice = Math.random();
    if (dice < 0.4) this.go('wash', between(1.6, 3));
    else if (dice < 0.8) {
      this.goal = between(left, right);
      this.go('run');
    } else this.go('sit', between(1.5, 3));
  }

  draw(c) {
    if (this.state === 'hidden') return;
    const p = this.pose;
    const t = this.clock;
    c.save();
    c.translate(this.x, this.ledge.y - this.lift);
    c.scale(this.side, 1);
    c.translate(0, -20);
    c.rotate((this.tilt ?? 0) * (this.state === 'leap' ? 1 : 0.6));
    c.translate(0, 20);
    c.lineCap = 'round';
    c.lineJoin = 'round';

    const walking = clamp(this.speed / 40, 0, 1);
    const running = clamp((this.speed - 90) / 90, 0, 1);
    const crouching = this.state === 'crouch' ? 1 : 0;
    const wiggle = crouching * Math.sin(t * 26) * 1.6 * clamp(this.age * 2, 0, 1);
    const breath = Math.sin(t * (this.state === 'sleep' ? 1.6 : 2.6)) * 0.5;
    const bob = walking * Math.sin(this.step_ * TAU * 2) * (1 + running * 1.6);
    const hip = { x: p.hx + wiggle * 0.4, y: p.hy + bob + wiggle * 0.5 };
    const chest = { x: p.cx, y: p.cy - bob * 0.8 - breath * 0.4 };
    const head = { x: p.x + this.gaze.x * 1.5, y: p.y - bob * 0.5 - breath * 0.6 + this.gaze.y * 2 };
    if (this.state === 'wash') head.y += Math.sin(t * 11) * 1.4;

    const foot = (x, y, phase) => {
      const s = (this.step_ + phase) % 1;
      const stride = mix(8, 19, running);
      const swing = s < 0.5 ? s * 2 : 0; // in the air for the first half
      const along = s < 0.5 ? mix(-stride, stride, swing) : mix(stride, -stride, (s - 0.5) * 2);
      return { x: x + along * walking, y: y - Math.sin(swing * Math.PI) * 6 * walking * (1 + running * 0.5) };
    };
    const gallop = running > 0.5;
    const near = {
      front: foot(p.fx, p.fy, 0),
      hind: foot(p.rx, p.ry, gallop ? 0.55 : 0.75),
    };
    // The far paw stays down when the near one washes or reaches.
    const lifted = this.state !== 'leap' && p.fy < -8;
    const far = {
      front: lifted ? { x: 10, y: this.state === 'reach' ? p.fy + 9 : 0 } : foot(p.fx + 4, p.fy * 0.85, gallop ? 0.12 : 0.5),
      hind: foot(p.rx + 5, p.ry * 0.7, gallop ? 0.67 : 0.25),
    };
    if (this.state === 'wash') near.front.y += Math.sin(t * 11) * 2.5;
    if (this.state === 'reach') {
      near.front.x += Math.sin(t * 19) * 5;
      near.front.y += Math.cos(t * 19) * 6;
      far.front.y += Math.sin(t * 19) * 6;
    }

    this.tail(c, hip, p);
    leg(c, { x: chest.x + 1, y: chest.y + 5 }, far.front, 1, true);
    leg(c, { x: hip.x + 2, y: hip.y + 3 }, far.hind, -1, true);

    // Body: from the rump over the back to the chest and under the belly.
    const body = new Path2D();
    const arch = crouching ? 0 : 3;
    body.moveTo(hip.x - 11, hip.y + 2);
    body.bezierCurveTo(hip.x - 11, hip.y - 11, hip.x + 1, hip.y - 12 - arch * 0.4, (hip.x + chest.x) / 2, (hip.y + chest.y) / 2 - 10.5 - arch * 0.5);
    body.bezierCurveTo(chest.x - 4, chest.y - 12, chest.x + 9, chest.y - 11, chest.x + 9, chest.y);
    body.bezierCurveTo(chest.x + 9, chest.y + 10, chest.x - 2, chest.y + 11, (hip.x + chest.x) / 2, (hip.y + chest.y) / 2 + 10);
    body.bezierCurveTo(hip.x + 4, hip.y + 13, hip.x - 11, hip.y + 12, hip.x - 11, hip.y + 2);
    const neck = new Path2D();
    neck.moveTo(chest.x + 1, chest.y - 2);
    neck.lineTo(head.x - 2, head.y + 4);
    stroke(c, body, LINE, 4.5);
    stroke(c, neck, LINE, 19);
    fill(c, body, FUR);
    stroke(c, neck, FUR, 15);
    c.save();
    c.clip(body);
    c.translate((hip.x + chest.x) / 2, (hip.y + chest.y) / 2);
    c.rotate(Math.atan2(chest.y - hip.y, chest.x - hip.x));
    for (const x of [-15, -6.5, 1.5, 9.5]) line(c, STRIPE, 3.2, x + 1, -16, x - 1, -4.5);
    c.restore();
    // The pale chest shows while it sits.
    if (chest.y < hip.y - 6) blob(c, CREAM, chest.x + 5.5, chest.y + 1, 3.6, 7.5, -0.2);

    thigh(c, hip, near.hind, p);
    leg(c, { x: hip.x - 1, y: hip.y + 3 }, near.hind, -1, false);
    leg(c, { x: chest.x + 2, y: chest.y + 4 }, near.front, 1, false);
    this.face(c, head, p);
    c.restore();

    for (const heart of this.hearts) {
      c.globalAlpha = clamp(1.3 - heart.age, 0, 1);
      love(c, heart.x + Math.sin(heart.age * 5) * 3, this.ledge.y - heart.y - heart.age * 20, 4.2);
      c.globalAlpha = 1;
    }
  }

  tail(c, hip, p) {
    const t = this.clock;
    const nervous = this.state === 'crouch' ? 7 : this.state === 'watch' ? 4 : 1.5;
    const sway = (this.state === 'sleep' ? 0.02 : 0.13) * (nervous > 3 ? 1.5 : 1);
    let x = hip.x - 8;
    let y = hip.y + 1;
    let angle = p.tail;
    const points = [[x, y]];
    for (let i = 0; i < 9; i += 1) {
      angle += p.curl * (i < 5 ? 0.35 : 0.62) + Math.sin(t * nervous - i * 0.7) * sway;
      x += Math.cos(angle) * 4.1;
      y += Math.sin(angle) * 4.1;
      const ground = -2.5;
      if (y > ground && this.lift < 4) y = ground; // it lies on the ledge
      points.push([x, y]);
    }
    const path = new Path2D();
    path.moveTo(...points[0]);
    for (let i = 1; i < points.length - 1; i += 1) {
      const [ax, ay] = points[i];
      const [bx, by] = points[i + 1];
      path.quadraticCurveTo(ax, ay, (ax + bx) / 2, (ay + by) / 2);
    }
    stroke(c, path, LINE, 9.5);
    stroke(c, path, FUR, 5.6);
    for (const i of [3, 5]) blob(c, STRIPE, points[i][0], points[i][1], 1.7, 2.7, Math.atan2(points[i + 1][1] - points[i][1], points[i + 1][0] - points[i][0]));
    const [ex, ey] = points[8];
    blob(c, CREAM, ex, ey, 2.9, 2.9, 0);
  }

  face(c, head, p) {
    const gx = this.gaze.x;
    const gy = this.gaze.y;
    const open = this.still ? p.eyes : p.eyes * (this.blink < 0 ? 0.08 : 1);
    const happy = this.state === 'purr';
    c.save();
    c.translate(head.x, head.y);
    c.rotate(p.lean + gy * 0.22 + (happy ? Math.sin(this.clock * 3) * 0.08 : 0));
    const ear = (x, tip, back) => {
      const path = new Path2D();
      path.moveTo(x - 5, -6);
      path.lineTo(x + tip, -19 + back);
      path.lineTo(x + 5.5, -7);
      path.closePath();
      stroke(c, path, LINE, 4);
      fill(c, path, FUR);
      const inner = new Path2D();
      inner.moveTo(x - 2, -8);
      inner.lineTo(x + tip, -15.5 + back);
      inner.lineTo(x + 3, -8.5);
      fill(c, inner, PINK);
    };
    const flat = this.state === 'crouch' || this.state === 'leap' ? 3.5 : 0;
    const twitch = Math.sin(this.clock * 1.7) > 0.96 ? 1.5 : 0;
    ear(-6.5 + gx, -2 - flat * 0.6, flat);
    ear(5.5 + gx, 2 - flat - twitch, flat);
    const skull = new Path2D();
    skull.ellipse(0, 0, 13, 11, 0, 0, TAU);
    stroke(c, skull, LINE, 4);
    fill(c, skull, FUR);
    c.save();
    c.clip(skull);
    for (const x of [-3.5, 0, 3.5]) line(c, STRIPE, 1.9, x + gx * 2, -12, x * 0.8 + gx * 2, -6.5);
    line(c, STRIPE, 1.8, -13, 1.5, -9.5, 1.5);
    line(c, STRIPE, 1.8, 13, 1.5, 11, 1.5);
    blob(c, CREAM, gx * 3.6, 6.4 + gy, 6.6, 5, 0);
    c.restore();
    // Eyes: wide and dark when something moves.
    const wide = this.light ? 1 : 0.55;
    for (const x of [-5.2, 5.2]) {
      const ex = x + gx * 3.4;
      const ey = -0.6 + gy * 1.6;
      if (happy || open < 0.3) {
        const lid = new Path2D();
        lid.arc(ex, ey + (happy ? 1.6 : -1), 2.7, happy ? Math.PI * 1.1 : 0.15, happy ? Math.PI * 1.9 : Math.PI - 0.15);
        stroke(c, lid, LINE, 1.6);
        continue;
      }
      blob(c, LINE, ex, ey, 3.9, 4.2 * open, 0);
      blob(c, '#a5e06c', ex, ey, 3.1, 3.4 * open, 0);
      blob(c, LINE, ex + gx * 0.9, ey + gy * 0.9, mix(1, 2.3, wide), 2.9 * open, 0);
      blob(c, '#fff', ex + gx * 0.9 + 0.9, ey + gy * 0.9 - 1.2, 0.85, 0.85, 0);
    }
    const nx = gx * 4.4;
    const ny = 4 + gy * 1.4;
    const nose = new Path2D();
    nose.moveTo(nx - 1.7, ny - 1);
    nose.lineTo(nx + 1.7, ny - 1);
    nose.lineTo(nx, ny + 1);
    nose.closePath();
    fill(c, nose, '#d9695f');
    const mouth = new Path2D();
    mouth.moveTo(nx - 2.6, ny + 2.6);
    mouth.quadraticCurveTo(nx - 1, ny + 3.6, nx, ny + 1.4);
    mouth.quadraticCurveTo(nx + 1, ny + 3.6, nx + 2.6, ny + 2.6);
    stroke(c, mouth, LINE, 1);
    c.restore();
  }
}

function fill(c, path, colour) {
  c.fillStyle = colour;
  c.fill(path);
}

function stroke(c, path, colour, width) {
  c.strokeStyle = colour;
  c.lineWidth = width;
  c.stroke(path);
}

function line(c, colour, width, x0, y0, x1, y1) {
  c.strokeStyle = colour;
  c.lineWidth = width;
  c.beginPath();
  c.moveTo(x0, y0);
  c.lineTo(x1, y1);
  c.stroke();
}

function blob(c, colour, x, y, rx, ry, angle) {
  c.fillStyle = colour;
  c.beginPath();
  c.ellipse(x, y, rx, ry, angle, 0, TAU);
  c.fill();
}

/** A leg with one joint, which bends forwards (1) or backwards (-1), and its paw. */
function leg(c, root, foot, bend, far) {
  const dx = foot.x - root.x;
  const dy = foot.y - 2 - root.y;
  const long = Math.hypot(dx, dy) || 1;
  // The shorter the way, the more it bends.
  const out = clamp(24 - long, 0, 9) * bend;
  const knee = { x: root.x + dx / 2 - (dy / long) * out, y: root.y + dy / 2 + (dx / long) * out };
  const path = new Path2D();
  path.moveTo(root.x, root.y);
  path.quadraticCurveTo(knee.x, knee.y, foot.x, foot.y - 2.6);
  const paw = new Path2D();
  paw.ellipse(foot.x + 1.3, foot.y - 2.3, 4.1, 2.6, 0, 0, TAU);
  stroke(c, path, LINE, 9.4);
  stroke(c, paw, LINE, 3.6);
  stroke(c, path, far ? FUR_FAR : FUR, 6);
  fill(c, paw, far ? '#cdb592' : CREAM);
}

/** The round of the hind leg, large when the cat sits on it. */
function thigh(c, hip, foot, p) {
  const sits = clamp((p.hy + 20) / 8, 0, 1);
  const x = hip.x + mix(-1, 3, sits);
  const y = hip.y + mix(3, 2, sits);
  const round = new Path2D();
  round.ellipse(x, y, mix(7, 10, sits), mix(8.5, 9.5, sits), 0.3, 0, TAU);
  c.save();
  c.globalAlpha = 0.55;
  stroke(c, round, STRIPE, 1.6);
  c.restore();
  fill(c, round, FUR);
}

function love(c, x, y, r) {
  const path = new Path2D();
  path.moveTo(x, y + r);
  path.bezierCurveTo(x - r * 2, y - r * 0.4, x - r * 0.9, y - r * 1.5, x, y - r * 0.4);
  path.bezierCurveTo(x + r * 0.9, y - r * 1.5, x + r * 2, y - r * 0.4, x, y + r);
  fill(c, path, '#ff6b6b');
}

// ---------------------------------------------------------------- its own thread
//
// The program takes the page's thread for a moment when it starts, and a cat
// that freezes is no cat. So it runs in a worker where the browser can
// (title.js starts this file as one), else on the page.

/** Draw the cat on this canvas from now on. Returns what takes the page's news. */
export function keep(canvas) {
  const cat = new Cat();
  // Drawn by the processor: it is small, and the graphics card is busy with the game's first picture.
  const c = canvas.getContext('2d', { willReadFrequently: true });
  const next = globalThis.requestAnimationFrame ?? ((draw) => setTimeout(() => draw(performance.now()), 16));
  let scale = 1;
  let awake = true;
  let drawing = false;
  let last = 0;
  let every = 0; // milliseconds between two pictures, at least

  const picture = (now) => {
    drawing = false;
    if (!awake) return;
    if (now - last < every) {
      again();
      return;
    }
    if (cat.still) {
      cat.pose = { ...POSES.sit };
      cat.state = 'sit';
      cat.x = cat.ledge.left + (cat.ledge.right - cat.ledge.left) * 0.3;
    } else {
      if (cat.state === 'hidden') cat.enter(cat.ledge.left + (cat.ledge.right - cat.ledge.left) * 0.12);
      cat.step((now - last) / 1000);
    }
    last = now;
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.clearRect(0, 0, canvas.width, canvas.height);
    c.scale(scale, scale);
    cat.draw(c);
    if (!cat.still) again();
  };
  const again = () => {
    if (!drawing) next(picture);
    drawing = true;
  };

  return (news) => {
    if (news.size) {
      [canvas.width, canvas.height, scale] = news.size;
      cat.ledge = news.ledge;
      cat.x = clamp(cat.x, cat.ledge.left, cat.ledge.right);
    }
    if ('light' in news) cat.light = news.light;
    if ('still' in news) cat.still = news.still;
    if ('awake' in news) awake = news.awake;
    if ('every' in news) every = news.every;
    again();
  };
}

if (typeof WorkerGlobalScope !== 'undefined') {
  let tell;
  onmessage = ({ data }) => {
    if (data.canvas) tell = keep(data.canvas);
    tell(data);
  };
}
