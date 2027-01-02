"""The officers of the dream base: Kell, Rex, the three pilots and the Colonel."""

from dataclasses import dataclass

from ink import INK, MOUTH, PAPER, Drawing

ALL = ("calm", "angry", "uneasy", "glad")
PILOTS = ("calm", "uneasy")


@dataclass(frozen=True)
class Skin:
    base: str
    shade: str
    deep: str
    light: str


@dataclass(frozen=True)
class Person:
    name: str
    ground: str
    skin: Skin
    hair: str
    jaw: str
    nose: str
    hat: str
    clothes: str
    iris: str
    tilt: float
    eye_line: int
    moods: tuple[str, ...]


CAST = (
    Person("kell", "#e6dcc0", Skin("#eda469", "#b65c3f", "#71352d", "#ffda97"),
           "crew", "square", "broken", "", "service", "#7997a0", -1, 92, ALL),
    Person("rex", "#efc477", Skin("#ffb978", "#d6774a", "#8d402b", "#ffe2a3"),
           "brown", "oval", "short", "garrison", "khaki", "#92512c", 2, 99, ALL),
    Person("park", "#26aec6", Skin("#f5b67f", "#bb6648", "#813d34", "#ffe0a5"),
           "part", "lean", "straight", "phones", "navy", "#754330", -4, 94, PILOTS),
    Person("ortiz", "#f3725c", Skin("#d98a57", "#9e4736", "#602733", "#ffbd73"),
           "bun", "heart", "button", "phones", "navy", "#7a3e20", 1, 100, PILOTS),
    Person("vance", "#cbc6df", Skin("#ffd1a5", "#d58669", "#904953", "#ffefc7"),
           "tousled", "narrow", "long", "pushed", "navy", "#69919b", 5, 93, PILOTS),
    Person("colonel", "#842e43", Skin("#efab7f", "#bf6b55", "#7e3d3a", "#ffdb9f"),
           "white", "jowls", "bulb", "peaked", "dress", "#6b7872", 1, 105, ("calm",)),
)


def uniform(a):
    style = a.p.clothes
    s, f, l = a.s, a.path, a.line
    base, dark, edge = {
        "service": ("#78713c", "#46432b", "#afa25b"),
        "khaki": ("#bfa04f", "#7d612e", "#f7d479"),
        "navy": ("#385274", "#202c48", "#6386a3"),
        "dress": ("#405238", "#233327", "#819055"),
    }[style]
    f("M-10 212 L-7 189 Q8 176 38 164 L57 147 L139 149 L157 164 Q182 171 207 188 L210 212Z", base, 7)
    f("M-3 209 L0 190 L49 167 L61 195 L112 213Z M151 171 L211 190 L210 206 L169 197Z", dark)
    f("M41 158 L51 138 L71 131 L141 143 L157 161 L145 212 L66 213Z", dark, 6)
    f("M53 111 L134 126 L137 174 L119 211 L91 211 L52 170Z", s.shade, 6)
    f("M55 125 L143 147 L139 179 L115 195 L90 190 L67 174Z")
    f("M59 143 L91 180 L74 171 L83 187 L56 166Z", s.deep)
    f("M43 147 L60 157 L107 210 L83 214 L43 184 L25 186Z", base, 6)
    f("M42 153 L50 162 L43 167 L40 178 L31 181Z", edge)
    f("M140 150 L156 162 L169 191 L150 186 L129 211 L110 211 L140 173Z", base, 5.5)
    f("M151 164 L164 186 L153 182 L128 202Z", edge)
    l("M32 187 L49 204 M159 191 L150 204", 4)
    if style in ("service", "dress"):
        f("M6 199 L31 186 L13 200Z M152 170 L160 184 L153 180 L145 183Z", edge)
        f("M-5 188 L34 168 L31 181 L-5 199Z", base, 4)
        f("M0 187 L27 174 L20 180 L3 189Z", edge)
        if style == "service":
            # Silvery oak leaf pins, one on each lapel.
            for t in ("translate(63 184) rotate(-40)", "translate(144 185) rotate(39) scale(.83)"):
                a.group(t)
                f("M0 12 L-3 7 Q-13 7 -10 -1 L-7 -2 Q-10 -9 -4 -8 Q0 -19 4 -8 Q11 -8 7 -2 L10 -1 Q13 6 3 7 L2 12Z", "#b8c6d6", 3.5)
                f("M0 -10 L1 -4 L6 -6 L3 0 L8 -2 L2 5 L0 4Z", PAPER)
                f("M0 7 L-1 1 L-7 -2 L-3 3 L-7 3Z", "#58637c")
                a.end()
        else:
            a.group("translate(169 183) rotate(11)")
            f("M-3 -3 H33 V17 H-3Z", INK)
            for x, c in enumerate(("#ba3536", "#ffce51", "#387b9b", PAPER, "#ae3533")):
                f(f"M{x*6} 0 h6 v6 h-6Z M{24-x*6} 9 h6 v5 h-6Z", c)
            a.end()
    elif style == "khaki":
        f("M74 183 L98 190 L123 187 L115 208 L92 208Z", "#fff0bf", 4)
        f("M-6 189 L32 170 L28 184 L-6 204Z", base, 4)
        f("M53 177 L68 186 L58 191Z M141 186 L149 177 L154 184Z")
    else:
        f("M2 189 L25 177 L22 184 L2 194Z M164 173 L195 186 L183 185 L169 181Z", edge)
        f("M31 190 L39 191 L51 209 L34 201 L19 204Z", dark)
        f("M150 166 L157 174 L149 172 L142 177Z", "#8ca3b7")
        l("M43 185 L58 199 M157 186 L147 198", 3.5, dark)


# The side of each head, from the crown around the far cheek to the ear.
JAWS = {
    "square": "M38 107 L34 65 Q36 20 93 19 Q160 13 169 55 L172 78 L169 91 L174 105 L168 147 L143 176 Q138 182 129 182 L96 182 Q89 181 84 177 L50 152 L43 128Z",
    "oval": "M39 107 L35 65 Q44 25 108 26 Q160 27 168 64 L172 87 L169 98 L172 113 Q170 131 156 154 L142 174 Q135 182 125 184 L108 184 Q98 183 91 178 L63 156 Q47 145 44 125Z",
    "lean": "M39 101 L32 57 Q58 21 106 23 Q164 23 170 68 L170 81 L168 93 L173 105 L166 124 L164 145 L137 178 Q131 184 120 184 L107 183 L63 150 L50 123Z",
    "heart": "M39 106 L33 72 Q40 33 104 32 Q162 33 169 67 L170 84 L168 96 L172 111 Q171 129 155 150 L135 174 Q128 182 117 182 Q108 182 99 176 L67 155 Q51 144 44 125Z",
    "narrow": "M37 101 L38 63 Q42 27 99 20 Q156 18 167 60 L170 81 L168 92 L171 106 L164 122 L162 143 L143 174 Q138 183 128 185 L108 185 L69 161 Q57 154 52 137 L46 121Z",
    "shouting": "M38 107 L34 65 Q36 20 93 19 Q160 13 169 55 L172 78 L169 91 L174 105 L168 147 L144 184 Q138 191 129 191 L99 191 Q91 190 86 185 L50 152 L43 128Z",
    "jowls": "M37 109 L33 69 L159 57 L173 88 L170 101 L175 116 L168 129 Q175 147 157 160 L143 178 Q138 184 128 184 L102 184 Q92 184 84 179 L54 156 L43 125Z",
}


def head(a):
    p, s, f, l = a.p, a.s, a.path, a.line
    jaw = JAWS["shouting" if a.m == "angry" and p.jaw == "square" else p.jaw]
    f(jaw, s.base)
    a.clip("jaw", jaw)
    # Warm side plane, wedge of reflected colour and the turn of the jaw.
    f("M10 20 L137 18 L97 48 L75 55 L70 70 L58 82 L64 102 L82 114 L88 113 L81 123 L92 141 L90 152 L103 171 L147 176 L178 133 L182 197 L28 194Z", s.shade)
    f("M37 71 L63 80 L55 100 L67 125 L58 118 L64 138 L88 164 L111 188 L48 179Z", s.deep)
    f("M61 109 L79 118 L72 121 L77 131Z", s.base)
    f("M132 55 Q156 48 160 52 L166 76 L158 72 L156 67 L132 71 L139 65 L108 70Z", s.light)
    f("M171 102 L169 114 L163 127 L158 133 L155 122 L141 116Z", s.light)
    f("M97 118 L107 113 Q99 120 96 126 L85 124Z", s.light)
    if p.jaw == "square":
        # The stubble is a shadow first. Use small clusters at the edges
        # of that shadow for the larger versions of the portrait.
        f("M38 91 L56 97 L64 123 L77 132 L88 152 Q96 159 112 160 L132 159 L142 156 L149 143 L159 134 L170 113 L184 156 L155 204 L88 202 L39 165Z", "#995947")
        f("M40 93 L55 113 L62 135 L75 147 L89 167 L113 179 L145 175 L131 197 L52 182Z", "#623939")
        f("M86 150 L105 160 L124 162 L142 156 L146 166 L136 175 L109 176 L98 170Z", "#d38a56")
        f("M105 164 Q121 166 137 162 L127 169 L114 170Z", s.base)
        for x, y in [(60,135),(64,139),(71,146),(73,152),(77,152),(86,155),(89,160),
                     (93,168),(100,170),(119,177),(124,176),(138,172),(142,167),
                     (151,152),(156,150),(158,143),(164,133)]:
            f(f"M{x} {y} l{1 if x<110 else -1} -4 l1 5Z", "#482632", 1.15, "#482632")
        f("M63 104 Q71 113 85 118 L77 117 L82 127Z", s.deep)
        f("M71 109 L87 114 L96 112 L89 117Z", s.shade)
        f("M87 134 L83 125 L96 130Z", s.base)
        f("M151 130 L160 124 L153 133Z", s.shade)
    elif p.jaw in ("lean", "narrow"):
        f("M57 103 L81 115 L96 117 L83 124 L89 144 L97 159 L68 134Z", s.shade)
        f("M59 103 L73 115 L86 119 L74 119 L80 132Z", s.deep)
        f("M167 113 L157 126 L157 140 L167 125Z", s.shade)
        f("M106 163 Q120 166 137 161 L121 172 L112 170Z", s.light)
    else:
        f("M106 166 Q118 161 136 164 L129 170 Q117 171 106 166Z", s.light)
    if p.jaw == "lean":
        f("M151 123 L165 113 L160 127 L157 143 L155 129Z", s.shade)
        f("M72 116 L94 117 L83 121Z M85 133 L95 145 L91 143Z", s.deep)
    if p.jaw == "heart":
        f("M62 114 Q77 124 90 122 L83 136 L65 127Z", s.shade)
        f("M90 159 Q112 176 132 169 L120 180 L104 177Z", s.shade)
    if p.jaw == "oval":
        f("M146 149 Q160 139 166 119 Q164 137 152 152 L141 166Z", s.light)
    if p.jaw == "jowls":
        f("M55 111 L80 123 Q81 135 72 144 L88 164 L99 175 L80 167 L54 153Z", s.shade)
        f("M83 125 L66 120 L78 131Z M161 120 Q166 136 157 146 L160 135Z", s.deep)
        f("M155 149 Q163 141 164 135 L166 144 L155 156Z", s.light)
    a.end()
    l(jaw, 6.6)


def ear(a):
    f, s = a.path, a.s
    f("M49 97 Q29 72 17 89 Q8 104 28 124 Q39 138 50 123", s.shade, 6)
    f("M19 103 Q16 77 39 94 L43 102 Q26 88 19 103Z M30 118 L46 116 Q41 131 30 118Z", s.base)
    f("M22 110 Q17 92 34 96 L43 108 Q44 119 33 119 L28 113 L32 108 Q29 100 22 110Z", s.deep)
    f("M23 107 Q24 85 42 102 L44 108 Q42 114 36 115 Q33 109 37 106 Q27 94 23 107Z")


@dataclass(frozen=True)
class Gaze:
    upper: str
    lower: str
    brow: str
    radius: float
    focus: float
    lift: float


# Local coordinates run from the outer corner to the tear duct.
GAZE = {
    "stern": Gaze("M0 -6 Q18 -11 43 -1", "Q34 11 16 9 Q5 7 0 -6Z",
                  "M-6 -8 L0 -19 L5 -21 Q16 -21 40 -11 L47 -14 L44 -2 Q36 0 28 -5 L9 -13Z", 8.6, 4, -1),
    "angry": Gaze("M0 -11 Q15 -10 43 3", "Q29 15 11 9 Q2 6 0 -11Z",
                  "M-5 -12 L0 -24 L8 -26 Q32 -10 41 -9 L48 -14 L46 2 Q42 5 33 1 L6 -16Z", 7.3, 4, 0),
    "hollow": Gaze("M1 -2 Q14 -19 39 -9 L43 -3", "Q42 11 24 11 Q6 10 1 -2Z",
                   "M-6 -7 Q1 -18 12 -19 L30 -24 L41 -30 L45 -18 L37 -15 L7 -12Z", 6.6, 1, 0),
    "halfsmile": Gaze("M0 -2 Q18 -16 42 -3", "Q32 5 12 6 L5 5Z",
                      "M-5 -8 Q1 -24 21 -20 L43 -15 L44 -7 L9 -13Z", 8.2, 5, -3),
    "soft": Gaze("M1 -4 Q19 -17 40 -5 L43 1", "Q35 13 15 10 Q5 8 1 -4Z",
                 "M-4 -9 Q3 -21 15 -21 L26 -21 L40 -24 L42 -16 Q32 -13 11 -15Z", 9.8, 5, -1),
    "uneasy": Gaze("M1 -1 Q16 -20 39 -9 L44 1", "Q34 15 14 11 Q5 9 1 -1Z",
                   "M-5 -7 L3 -17 Q29 -20 38 -31 L43 -24 L41 -20 Q28 -13 8 -13Z", 8, -3, -.5),
    "glad": Gaze("M0 0 Q17 -21 42 -3", "Q28 2 8 6Z",
                 "M-5 -10 Q3 -24 18 -24 L42 -18 L43 -11 Q6 -22 -5 -10Z", 9.4, 4, -4),
    "tense": Gaze("M0 -5 Q18 -12 38 -8 L44 -1", "Q33 12 11 7 L5 3Z",
                  "M-6 -10 Q4 -18 20 -19 L39 -25 L44 -15 L37 -14 L7 -14Z", 7, -4, -.5),
    "keen": Gaze("M0 -7 Q12 -10 32 -6 L44 0", "Q33 13 12 6Z",
                 "M-6 -15 L9 -21 Q32 -14 43 -15 L44 -8 L6 -15Z", 8.5, 6, -2),
    "bright": Gaze("M0 -5 Q22 -19 42 -4 L44 1", "Q36 13 17 9 Q7 7 0 -5Z",
                   "M-5 -11 Q0 -20 10 -24 Q29 -25 42 -20 L42 -14 Q9 -25 -5 -11Z", 10.4, 4, -2),
    "spent": Gaze("M0 2 Q17 -3 43 -2", "Q38 12 13 9 L5 7Z",
                  "M-5 -7 Q-1 -15 6 -15 Q28 -14 39 -17 L41 -11 L10 -9Z", 8.8, 3, -1),
    "tired": Gaze("M0 1 Q16 -9 42 -3", "Q29 12 9 7Z",
                  "M-5 -5 L1 -16 L4 -14 L11 -19 Q30 -18 42 -21 L44 -13 L37 -10 L29 -12 L9 -10Z", 8.5, 4, -1),
}
AT_REST = {"kell": "stern", "rex": "soft", "park": "keen", "ortiz": "bright",
           "vance": "spent", "colonel": "tired"}


def eyes(a):
    f, l, s, who, m = a.path, a.line, a.s, a.name, a.m
    style = AT_REST[who] if m == "calm" else m
    if who == "kell":
        style = {"uneasy": "hollow", "glad": "halfsmile"}.get(m, style)
    if who == "park" and m == "uneasy":
        style = "tense"
    g = GAZE[style]
    for far in (False, True):
        sx = -.77 if far else 1
        sy = .87 if who == "park" else 1
        x = 162 if far else 65
        y = a.p.eye_line - (2 if far else 0)
        a.group(f"translate({x} {y}) scale({sx} {sy})")
        # The brow casts its own hard shadow. Keep a sliver of light at the nose.
        if m == "uneasy":
            f("M-7 -8 L8 -17 L41 -24 L49 -9 L44 6 L27 13 L6 9Z", s.shade)
        else:
            f("M-6 -14 L6 -17 L43 -13 L50 -14 L44 8 L23 12 L4 6Z", s.shade)
        if who in ("kell", "vance", "colonel"):
            bag = s.deep if who != "vance" else "#723b50"
            f("M-4 -7 Q17 -16 39 -7 L45 1 L41 9 L28 16 L14 14 L3 8Z", bag)
            f("M4 7 Q24 20 43 5 L36 14 L23 20Z", s.shade)
            f("M7 9 Q22 18 40 10 Q26 23 7 9Z", INK if who == "kell" else s.deep)
            if who == "vance":
                f("M4 5 Q27 18 42 4 L37 16 L24 20 L11 16Z", bag)
                f("M8 14 Q19 20 32 17 L25 20Z", "#4f2636")
                f("M13 12 L22 14 L32 13 L24 16Z", "#b86e6a")
            if not far:
                f("M-6 1 L-11 6 L0 4Z M-4 6 L-7 12 L1 8Z", s.deep)
        elif who == "park":
            f("M0 -5 L21 -10 L38 -6 L46 2 L34 10 L26 10 L13 7Z", s.deep)
            f("M9 8 L33 10 L24 13Z", s.shade)
        else:
            f("M-3 -7 Q18 -15 42 -6 L46 1 L34 8 L9 7Z", s.deep)
            f("M13 10 Q25 15 39 8 Q28 18 13 10Z", s.shade)

        eye = g.upper + " " + g.lower
        f(eye, PAPER)
        a.clip("eye" + str(int(far)), eye)
        f(g.upper + " Q16 -7 4 3Z", "#dacec3")
        radius = g.radius
        ix = 22 + (-g.focus + 1 if far else g.focus)
        iy = g.lift
        if who == "vance" and m == "uneasy":
            ix, radius, iy = (16 if far else 28), 6.4, -1
        rx = radius * (1.12 if far else 1)
        a.oval(ix, iy, rx, radius + 1, a.p.iris, 2.8)
        a.oval(ix, iy-1, rx*.64, radius*.74, INK)
        # Keep the reflected key light clear of the top lid, even in a squint.
        glint = {"stern": .3, "angry": .6, "spent": 2.5, "keen": 0, "tense": -1.5,
                 "tired": -.1, "glad": -4, "halfsmile": -2}.get(style, -3.4)
        a.oval(ix+(-3 if far else 3), glint, 3.1 if far else 2.8, 2.7, "#fff")
        a.end()
        l(eye, 3.5)
        l(g.upper, 4.5 if who != "ortiz" else 5.6)
        if who == "ortiz":
            f("M14 -8 L-5 -11 L-3 -6 L-9 -7 L5 2Z" if m == "calm"
              else "M14 -7 L-7 -9 L-4 -4 L-8 -4 L5 4Z")
        elif who in ("rex", "vance", "colonel") or m == "uneasy":
            f("M0 -6 Q10 -18 32 -14 Q10 -14 0 -6Z" if m == "uneasy" else
              "M-2 -4 Q9 -14 35 -10 Q10 -11 -2 -4Z", s.deep)
        if who == "ortiz" and m == "uneasy":
            a.group("translate(1 -3) scale(.96 .88)")
        elif who == "vance" and m == "uneasy":
            a.group("translate(0 3) rotate(6 28 -20)")
        elif m == "uneasy" and far:
            a.group("translate(1 -1) rotate(7 25 -22)")
        elif who == "rex" and m == "calm" and not far:
            a.group("rotate(-6 21 -14)")
        elif m == "glad" and not far:
            a.group("translate(0 -3) rotate(-5 20 -12)")
        else:
            a.group("translate(0 0)")
        brow_color = {"rex": "#532622", "vance": "#713323", "colonel": "#fff2cb"}.get(who, INK)
        f(g.brow, brow_color, 2.9 if brow_color != INK else 1.5)
        a.end()
        a.end()
    a.group(f"translate(0 {a.p.eye_line})")
    if style in ("stern", "angry"):
        f("M108 -21 Q118 -17 117 -3Z M124 -7 L129 -23 Q122 -19 124 -7Z", s.deep)
        f("M112 -20 L121 -11 L122 -21 L118 -17Z", s.shade)
    if who == "kell":
        if m != "uneasy":
            f("M76 -36 Q94 -32 105 -34 L138 -37 Q101 -27 76 -36Z M99 -27 L130 -31 L117 -26Z", s.shade)
        f("M61 -32 L62 -17 L64 -27 L62 -23Z", s.deep)
    elif m == "uneasy" and who not in ("vance", "park"):
        f("M99 -34 Q119 -41 137 -34 L116 -35Z M108 -29 L129 -30 L119 -32Z", s.shade)
    if who == "vance" and m == "uneasy":
        # A single bead clinging to the side of the cheek.
        f("M61 15 Q70 27 66 31 Q63 35 59 32 Q55 28 61 15Z", s.base, 2.3, s.deep)
        f("M62 19 Q69 29 63 29Z", PAPER)
    a.end()


def nose(a):
    s, f, l, n = a.s, a.path, a.line, a.p.nose
    a.group(f"translate(0 {a.p.eye_line})")
    if n == "broken":
        f("M115 -6 L120 0 L118 12 L123 22 L139 25 L135 32 L121 37 L108 32 Q100 29 104 24 L110 19Z", s.shade)
        f("M112 23 L122 11 L137 19 L139 25 L124 29 L117 25Z", s.base)
        f("M123 -3 L128 7 L125 12 L137 20 L132 24 L121 22 L123 13Z", s.light)
        f("M122 -2 L129 6 L128 11 L140 20 Q145 27 136 29 L121 34 L125 30 L135 25 L135 22 L123 12 L125 7Z")
        f("M108 20 Q103 28 110 27 Q115 27 120 33 L110 31 Q98 30 108 20Z")
        f("M109 31 L121 33 L134 30 L126 38 L118 37Z", s.deep)
        f("M106 30 Q94 35 90 48 Q92 36 106 30Z M137 30 L148 44 L144 35Z", s.deep)
    elif n == "short":
        f("M118 -3 L128 15 Q145 23 122 30 L107 25 L113 19Z", s.shade)
        f("M122 6 Q128 15 136 17 L127 21 L117 18Z", s.light)
        f("M124 2 Q127 10 136 15 Q143 24 124 27 L125 24 Q136 20 132 17 Q124 10 124 2Z")
        f("M106 23 Q111 17 119 25 Q113 23 108 25Z M113 26 L129 25 L122 31Z", s.deep)
    elif n == "straight":
        f("M117 -6 L123 15 L137 23 L121 31 L108 27 L111 20Z", s.shade)
        f("M122 1 L135 21 L125 24 L119 22Z", s.light)
        f("M125 2 L138 19 Q142 24 133 26 L122 29 L130 23 L134 21Z")
        f("M106 25 Q108 19 116 24 L120 28Z M116 28 L126 28 L121 32Z", s.deep)
    elif n == "button":
        f("M117 1 L122 12 L134 18 Q129 25 119 26 L105 21 L112 16Z", s.shade)
        f("M120 11 Q130 11 133 16 L126 19 L116 17Z", s.light)
        f("M129 8 Q145 20 123 23 Q135 17 129 8Z M107 21 Q108 14 118 22 L111 22Z")
        f("M114 22 L127 22 L120 27Z", s.deep)
    elif n == "long":
        f("M116 -4 L122 17 L136 28 L121 36 L105 31 L111 24Z", s.shade)
        f("M121 4 L137 25 L127 29 L119 26Z", s.light)
        f("M124 1 L138 23 Q144 30 132 32 L121 33 L135 27 L133 23Z")
        f("M105 29 Q111 23 119 31 L110 32Z M98 37 L105 31 L96 43Z", s.deep)
    else:
        f("M115 -4 L124 0 L134 12 Q147 28 123 30 L106 24Z", s.shade)
        f("M125 2 L140 18 L128 25 L115 19Z", s.base)
        f("M123 8 L136 14 L130 18 L119 17Z", s.light)
        l("M126 0 L137 13 Q145 22 129 26 M108 19 Q103 23 118 25", 4)
    a.end()


def mouth(a):
    f, l, s, m, who = a.path, a.line, a.s, a.m, a.name
    if who == "colonel":
        l("M97 151 Q118 168 145 150", 4.3)
        f("M109 164 L135 163 L125 168 L115 168Z", s.shade)
        f("M120 133 Q104 124 95 134 Q88 146 80 153 L92 152 L87 157 Q110 154 121 147 Q137 156 155 152 L152 147 L160 150 Q151 128 131 130Z", "#b6afac", 4.5)
        f("M96 136 Q105 126 119 135 L108 142 L112 141 L95 150 L101 143 L91 148Z M123 136 L134 131 Q145 133 151 146 L141 142 L147 148 L130 143 L134 147Z", PAPER)
        f("M90 119 L74 114 L83 121 L92 123Z M93 126 L83 135 L78 150 L86 136Z M151 122 L158 137 L158 129Z", s.deep)
        return
    if m == "angry" and who == "kell":
        d = "M87 154 Q94 134 109 135 L133 134 Q142 134 147 147 L149 161 Q149 170 144 171 Q122 165 99 170 L89 168Z"
        f(d, MOUTH)
        a.clip("roar", d)
        f("M90 149 L154 139 L155 156 L126 152 L90 160Z")
        f("M99 167 Q103 151 124 156 Q135 150 142 168Z", "#d14d49")
        f("M102 162 Q109 153 120 158Z", "#ff8871")
        f("M86 132 L148 126 L149 145 L135 143 L132 146 L110 146 L106 143 L100 148 L90 148Z", PAPER, 3)
        f("M91 163 L99 160 L102 163 Q122 160 140 164 L144 160 L152 163 L153 180 L89 180Z", PAPER, 3)
        a.end()
        l(d, 5)
        f("M87 149 L84 148 Q88 134 104 130Z M144 130 L152 142 L151 151Z")
        return
    if m == "angry":
        f("M90 154 L94 143 Q107 134 135 136 L144 140 L147 156 Q126 151 102 155 L96 158Z", PAPER, 4.6)
        f("M92 153 L99 144 L134 144 L144 147 L137 148 L104 148 L101 154Z M138 130 L151 145 L148 136Z")
        f("M103 160 L139 159 L128 165 L113 164Z", s.shade)
        return
    if m == "glad":
        if who == "kell":
            f("M85 135 Q104 152 144 141 L140 146 Q110 156 89 145 L85 149Z")
            f("M105 154 L133 152 L125 157 L112 157Z", s.deep)
            f("M77 133 L90 138 L82 138 L77 144Z M149 137 L153 144 L146 141Z", s.deep)
        else:
            f("M86 137 Q114 144 149 134 Q141 160 120 162 Q98 160 86 137Z", MOUTH, 5)
            f("M93 141 Q117 145 144 138 L136 147 Q116 153 100 148Z", PAPER)
            f("M110 157 Q125 151 133 155 L124 159Z", "#ed7d6b")
            f("M79 142 L84 132 L94 133 L86 135Z M143 129 L150 132 L153 139Z")
            f("M109 166 L132 164 L122 170Z", s.shade)
        return
    if m == "uneasy":
        if who == "kell":
            f("M91 153 Q93 144 101 143 L116 142 L123 140 L137 141 Q143 142 145 153 L132 151 L111 153 L102 151Z", MOUTH, 4)
            f("M101 145 L136 143 L139 146 L103 148Z", PAPER)
            f("M101 156 Q114 154 130 156 L125 159 L110 160Z", s.deep)
        elif who == "park":
            f("M91 149 L98 141 Q110 136 124 139 L137 140 L145 149 Q130 145 119 146 L105 146Z", PAPER, 4.2)
            f("M107 152 L133 150 L122 155Z", s.shade)
        elif who == "vance":
            f("M91 157 Q96 138 117 141 L133 139 Q142 142 145 158 L137 163 Q114 158 97 164Z", MOUTH, 4.8)
            f("M101 148 Q109 142 134 143 L136 149 L111 151Z", PAPER)
            f("M103 160 Q116 152 135 159Z", "#e67068")
            f("M98 168 L127 165 L118 170Z", s.shade)
        elif who == "ortiz":
            f("M94 149 Q106 134 126 136 Q136 138 141 146 L135 152 Q125 147 112 150 L101 153Z", MOUTH, 4.1)
            f("M103 144 Q120 135 134 143 Q122 142 103 146Z", PAPER)
            f("M103 154 Q111 151 131 152 Q121 160 111 158Z", "#a13f36")
            f("M108 154 L122 153 L116 156Z", s.light)
        else:
            f("M96 153 Q100 139 117 139 Q138 136 142 151 L138 155 L115 151 L100 156Z", MOUTH, 4.4)
            f("M104 145 Q117 139 134 143 L136 146 L111 148Z", PAPER)
            f("M104 160 L131 158 L125 163 L112 163Z", s.shade)
        return
    if who == "kell":
        f("M86 150 L91 141 Q100 141 112 139 L121 140 L132 139 L142 142 L147 149 Q136 144 125 146 L98 146 L90 150Z")
        f("M100 156 L111 150 L128 150 L137 154 Q114 153 100 156Z", s.deep)
        f("M140 137 L148 145 L145 137Z", s.shade)
    elif who == "rex":
        f("M89 149 L94 143 Q103 142 119 142 Q138 142 143 150 L134 149 Q114 145 97 148Z")
        f("M102 154 L129 152 L124 157 L111 158Z", s.shade)
    elif who == "park":
        f("M91 141 L109 142 L125 140 L138 141 L145 139 L142 144 Q116 148 101 146Z")
        f("M105 151 L134 148 L123 154 L111 155Z", s.shade)
    elif who == "ortiz":
        f("M86 131 Q106 144 147 131 Q132 158 114 155 Q96 153 86 131Z", MOUTH, 4.8)
        f("M93 138 Q112 144 141 135 L133 144 L102 147Z", PAPER)
        f("M106 151 Q120 146 130 149 Q120 155 106 151Z", "#f67868")
        f("M78 138 L83 129 L92 129 L85 132Z M145 127 L151 134 L150 128Z", s.deep)
        f("M101 158 Q117 163 134 154 L123 162 L111 163Z", s.deep)
    else:
        f("M88 153 L95 146 Q102 143 117 145 L137 145 L143 150 L123 150 Q100 148 88 153Z")
        f("M102 157 L129 155 L122 161Z", s.shade)


def crew(a):
    f = a.path
    f("M32 86 L28 60 L33 33 Q46 20 60 14 L79 9 L76 7 Q104 3 120 9 L118 6 Q146 12 156 23 L165 30 L171 47 L168 65 L159 48 L149 39 L115 51 L92 49 L70 40 L59 47 L55 76 L48 76 L46 103Z", "#302a2a", 6.5)
    f("M29 61 L34 38 L54 26 L72 39 L62 42 L57 56 L51 86 L44 95 L37 85 L31 82Z")
    f("M50 27 L75 38 L67 28 L93 43 L87 34 L108 44 L105 32 L115 41 L133 27 L127 39 L152 29 L166 44 L162 51 L149 40 L116 52 L95 49Z")
    f("M39 36 Q53 19 77 14 L69 22 L90 13 L85 20 L107 13 L98 24 L116 19 L106 29 L78 24 L83 29 L62 23Z", "#4e4440")
    f("M117 16 L131 13 Q154 20 161 32 L148 24 L152 30 L138 23 L116 30 L125 20 L109 24Z", "#6a605b")
    f("M132 14 L148 22 L137 20 L122 24Z M153 29 L159 31 L165 40Z", "#958579")
    f("M32 57 L43 43 L57 38 L49 53 L57 50 L51 70 L49 86 L41 90 L30 80Z", "#6a6666")
    f("M33 61 L44 50 L38 65 L52 51 L43 73 L42 84 L34 81Z", "#b9ae9e")
    f("M43 45 L55 41 L36 60Z M31 64 L35 76 L36 67 L44 81 L38 88 L28 83Z")
    f("M60 42 L89 51 L123 53 L146 43 L119 58 L98 56 L74 51 L64 56Z", a.s.shade)
    f("M72 40 L100 48 L90 47 L95 51Z M115 51 L139 41 L136 45Z")


def brown(a):
    f = a.path
    f("M23 85 L21 66 L26 36 L147 28 L166 43 L171 56 L168 75 L158 60 L132 61 L82 72 L74 67 L62 80 L55 103 L45 112Z", "#763621", 6)
    f("M24 56 L91 52 L80 67 L68 68 L71 80 L64 77 L56 90 L52 107 L42 97 L49 78 L26 77Z", "#411f1d")
    f("M28 64 L49 72 L55 89 L44 79 L29 81Z M146 43 L158 57 L136 55Z", "#ac5025")
    f("M33 77 L49 83 L55 92 L45 87Z M53 73 L62 77 L59 83Z", "#d36e34")
    f("M69 80 L76 66 L87 65 L164 45 L167 64 L143 64 L94 78Z", a.s.shade)


def garrison(a):
    f, l = a.path, a.line
    f("M21 59 L17 34 Q23 25 51 20 L101 14 L141 8 Q163 7 172 18 L178 44 L155 52 Q106 66 66 71 L28 65Z", "#777438", 7)
    f("M21 34 Q32 24 82 20 L115 15 L80 25 L127 17 L87 38 L42 43Z", "#afab55")
    f("M31 38 Q42 25 51 24 L48 31 L75 23 L68 32 L95 25 Q111 20 152 12 Q138 25 60 51Z", "#454325")
    f("M19 36 L59 48 Q78 42 88 41 L122 31 L166 14 L171 20 L176 43 Q134 60 65 71 L21 60Z", "#80803c", 4.7)
    f("M22 39 L55 49 L61 68 L24 59Z M64 50 L123 35 L97 47 L112 45 L80 57 L111 55 L65 68Z", "#575328")
    f("M63 50 Q118 37 164 18 L166 23 L141 33 L144 29 L106 42 L112 39Z M121 45 L169 24 L172 41 L150 49 L163 39 L141 46 L149 39Z", "#c6bc60")
    f("M35 25 Q51 18 87 16 L55 25 L55 32 Q93 22 124 18 L68 32 L56 40 L66 46 L56 46 L44 38 L46 25Z")
    l("M59 48 L65 69", 5)
    f("M24 47 L45 56 L46 59 L28 54Z M22 37 L53 48 L33 44Z", "#938538")
    f("M122 35 L165 19 L155 24Z M149 48 L172 38 L172 41Z", "#f3db7a")
    # Small plain metal rank bar on the folded side.
    a.group("translate(88 53) rotate(-14)")
    f("M-10 -4 L10 -4 L10 4 L-10 4Z", "#56555a", 3.2)
    f("M-9 0 L-2 -3 L7 -3 L1 1Z", "#c2b693")
    a.end()


def part(a):
    f = a.path
    f("M35 114 L16 93 L11 63 L15 67 Q10 33 57 14 L84 7 L82 12 Q114 1 126 14 Q159 9 177 46 L182 69 L174 65 L169 78 Q140 69 129 41 Q123 57 98 64 L105 56 Q86 72 70 76 L74 66 L55 83 L51 110Z", "#202333", 6.5)
    f("M22 58 L27 43 L51 26 L81 12 L75 19 L91 13 L103 19 L66 31 L81 31 L43 55 L53 43Z", "#34394c")
    f("M30 81 Q58 39 109 29 L65 57 L83 53 L58 75 L48 101 L38 105Z M110 44 L122 21 Q121 44 141 56 L129 55 L128 44 L111 57Z")
    f("M42 46 Q73 19 113 20 L99 28 L107 28 L73 43 L81 34Z M128 21 Q154 16 171 53 L154 39 L158 49 L141 31 L144 39Z", "#536077")
    f("M74 28 L100 20 L93 24Z M146 25 Q157 26 164 43Z M159 44 L166 51 L167 56Z", "#98adbc")
    f("M129 46 Q144 68 164 67 L161 75 L153 70 L147 72Z M123 54 L108 67 L83 75 L77 80 L67 81 L74 67Z", a.s.shade)


def forelock(a):
    f = a.path
    f("M113 25 Q108 49 67 73 L73 63 Q58 76 57 92 L77 75 Q109 60 113 25Z")
    f("M113 20 Q104 49 74 66 L83 53 L56 73 Q71 46 113 20Z", "#242738")
    f("M103 28 Q94 48 75 54 L86 44 L71 51Z", "#444d63")


def bun_back(a):
    f = a.path
    f("M22 72 Q3 64 7 38 Q5 15 24 14 Q37 1 57 8 Q75 7 81 28 L72 59 L45 80Z", "#28202d", 6.5)
    f("M12 43 Q11 21 31 18 L22 28 Q36 13 52 13 Q24 23 21 53 L19 39 L14 49Z M31 56 Q35 18 62 15 L52 24 L69 20 L43 44Z", "#594052")
    f("M34 25 Q41 9 65 13 L52 17 L53 19 L44 20Z", "#795461")
    f("M12 53 L15 40 L18 58 L28 33 L27 49 L50 28 L49 61 L23 67Z")
    f("M25 66 Q32 25 70 21 L83 42 L48 78Z", "#ea9a39", 5)


def bun(a):
    f = a.path
    f("M30 130 Q8 116 22 75 Q25 45 67 29 Q102 10 139 25 Q178 40 175 74 L171 90 L156 62 Q137 55 133 45 Q116 58 94 55 L102 51 Q87 59 70 60 Q60 63 56 81 L51 119Z", "#261e29", 6.5)
    f("M35 65 Q54 35 102 23 L81 33 L89 30 L57 49 L64 40Z M35 65 L55 47 L48 67 L40 70Z", "#4b3649")
    f("M39 93 L46 61 Q107 52 125 30 L101 56 L81 55 L62 66 L56 103 L66 118 L47 111Z")
    f("M72 38 Q114 11 141 27 L120 26 L97 41 L102 32 L78 46 L88 34Z M142 32 L160 43 L166 60 L157 51 L160 58Z", "#704f5b")
    f("M106 25 L118 23 L109 29 L94 33Z M150 36 L158 40 L161 47Z", "#bc8982")
    f("M62 66 L75 58 L111 51 L93 61 L126 54 L107 63 L80 64 L70 77Z M139 53 L158 62 L161 72Z", a.s.shade)
    f("M68 57 Q52 83 61 110 L52 98 L51 111 L46 72Z")
    f("M132 39 Q118 63 89 59 Q112 56 132 39Z M151 52 Q168 56 166 77Z")


def tousled(a):
    f = a.path
    f("M34 103 L16 84 L9 66 L22 70 Q8 44 23 32 L19 25 L41 26 L41 18 L57 20 Q78 6 104 12 L98 7 Q128 4 143 20 L151 11 L155 29 L176 28 L167 42 Q184 56 178 79 L166 69 L167 82 Q154 56 135 49 L141 60 Q127 58 115 47 L121 58 L96 51 L78 66 L77 60 L59 80 L55 103Z", "#874024", 6.5)
    f("M22 65 L31 72 L19 43 L41 55 L35 37 L62 48 L57 42 L85 42 L69 65 L72 55 L52 80 L51 97 L34 91Z", "#53252a")
    f("M25 33 L58 31 L51 23 L73 26 L71 19 L96 13 L87 22 L111 14 L106 23 L133 24 L122 31 L142 42 L117 35 L122 44 L94 34 L81 47 L85 34 L55 40Z", "#b75d2d")
    f("M85 22 L103 12 L97 21 L116 14 L112 21 L130 21 L117 25 L122 30 L102 26 L87 34 L93 26 L70 31Z M146 29 L168 34 L158 39 L171 60 L151 46Z", "#f19c48")
    f("M34 41 L49 46 L41 36 L70 45 L58 45 L62 53Z M104 51 L95 39 L113 56Z M137 52 L128 38 L146 55 L162 73Z")
    f("M71 75 L91 53 L111 59 L104 65 L92 58Z M135 53 L147 59 L156 71Z", a.s.shade)
    f("M137 25 Q151 25 162 52 L149 38 L149 43Z M124 10 L137 16 L126 15Z", "#ffbe66")
    f("M77 41 Q97 39 110 65 Q91 52 71 57Z", "#5c2820", 4.2)
    f("M76 39 Q89 37 101 57 L93 52 L95 56 L86 50 L65 55Z", "#964326")
    f("M64 39 L79 41 L88 48 L80 46 L83 50Z", "#cd6c34")


def white(a):
    f = a.path
    f("M22 91 L20 61 L36 53 L63 63 L58 87 L51 105 L47 115Z", "#d6cec2", 6.5)
    f("M24 70 L43 87 L50 82 L47 100 L34 86 L30 90Z", "#80757b")
    f("M39 65 L62 66 L52 91 L51 78 L42 84 L46 77 L31 82Z", PAPER)


def peaked(a):
    f, l = a.path, a.line
    f("M27 69 L8 52 Q8 32 53 16 L103 6 Q134 1 175 26 L193 43 L177 64 L133 72Z", "#425636", 7)
    f("M13 50 L32 30 L27 43 L64 29 L58 39 L107 25 L155 35 L171 29 L188 44 L178 61 L29 66Z", "#293623")
    f("M52 21 L108 9 L139 11 L172 30 L139 20 L149 25 L113 17 L76 26 L84 20Z", "#758347")
    f("M24 52 Q112 29 177 49 L171 65 L55 77 L29 69Z", "#282329", 5)
    f("M43 62 Q98 43 170 54 L169 60 L52 69Z", "#c98834", 3.6)
    f("M63 62 Q104 53 164 55 L116 58 L136 56Z", "#ffec95")
    a.oval(42,63,8,8,"#e6a33d",4)
    a.oval(44,61,3,3,"#fff1a7")
    f("M90 36 L105 35 L113 22 L121 35 L136 35 L127 46 Q125 55 112 58 Q99 53 98 46Z", "#ce872b", 4.5)
    f("M96 38 L107 38 L113 28 L119 38 L130 38 L119 43 L113 52 L107 43Z", "#ffda58")
    f("M113 28 L118 38 L113 42 L108 38Z", PAPER)
    f("M57 69 L171 66 L169 90 L119 85 L82 88 L64 97Z", a.s.shade)
    f("M51 69 Q108 55 169 60 L188 69 Q179 81 157 79 Q102 76 69 85Z", "#1e1f29", 6)
    f("M65 69 Q124 58 168 63 L181 69 L167 69 L174 74 L154 71 L110 68 L119 66Z", "#525461")
    f("M138 64 L165 64 L177 68Z", "#c3c6c2")


HAIR = {"crew": crew, "brown": brown, "part": part, "bun": bun,
        "tousled": tousled, "white": white}


def headset(a):
    f, l = a.path, a.line
    offset = -3 if a.p.hat == "pushed" else 0
    a.group(f"translate({offset} 0)")
    if a.p.hat == "pushed":
        band = "M31 90 Q17 51 46 23"
    elif a.name == "ortiz":
        band = "M30 91 Q43 29 105 23"
    else:
        band = "M26 90 Q22 26 95 11"
    l(band, 17)
    l(band, 7, "#475168")
    l(band, 2, "#bec8cf")
    f("M19 86 L18 71 L35 67 L40 83Z", "#41465a", 4)
    f("M22 73 L33 70 L34 74 L22 77Z", "#7b8496")
    f("M18 83 L36 77 Q51 78 55 106 L55 124 Q52 137 36 140 L17 132 L10 101Z", "#282537", 6.6)
    f("M24 86 L42 89 L49 101 L49 121 L42 128Z")
    f("M8 98 Q10 85 27 84 L37 91 L43 122 L36 133 L17 131 L8 119Z", "#47536b", 5.4)
    f("M12 98 L28 87 L35 93 L39 118 L33 112 L28 95Z", "#92a5b4")
    f("M8 107 L24 101 L30 107 L33 132 L18 130 L10 119Z", "#262a3c")
    f("M14 99 L24 96 L27 107 L16 110Z", "#48e8f2", 3.4)
    f("M16 99 L22 98 L20 104Z", PAPER)
    f("M34 84 L42 83 L48 92 L47 98Z M38 126 L39 116 L42 121Z", "#667086")
    f("M12 92 L26 86 L32 91 L25 89Z", "#c7dce1")
    a.end()


def boom(a):
    f, l = a.path, a.line
    x = 20 if a.p.hat == "pushed" else 23
    y = 155 if a.name == "vance" else 148
    curve = f"M{x} 124 Q{x+5} {y+19} 74 {y+4}"
    l(curve, 10)
    l(curve, 3, "#74849a")
    a.oval(x, 123, 7, 7, "#68768b", 4)
    a.oval(x+2, 121, 2.2, 2.2, "#b4c5d7")
    a.group(f"translate(74 {y+3}) rotate(-15)")
    f("M-11 -6 Q-8 -11 5 -10 Q12 -10 12 1 Q12 10 1 10 L-10 8Z", "#323444", 5.2)
    f("M-8 -5 L6 -7 L8 -4 L-7 -2Z", "#99a5b1")
    l("M0 1 L0 5 M5 1 L5 4", 2.3)
    a.end()


def portrait(person: Person, mood: str) -> bytes:
    """Build a standalone vector portrait, with the head posed over the collar."""
    a = Drawing(person.ground)
    a.p, a.s, a.m, a.name = person, person.skin, mood, person.name
    uniform(a)
    angle = person.tilt + {"calm": 0, "uneasy": 3, "angry": -3, "glad": -2}[mood]
    a.group(f"rotate({angle} 100 100)")
    if person.hair == "bun":
        bun_back(a)
    head(a)
    HAIR[person.hair](a)
    if person.hat in ("phones", "pushed"):
        headset(a)
    else:
        ear(a)
    eyes(a)
    mouth(a)
    nose(a)
    if person.hat == "garrison":
        garrison(a)
    elif person.hat == "peaked":
        peaked(a)
    elif person.hat in ("phones", "pushed"):
        if person.hair == "part":
            forelock(a)
        boom(a)
    a.end()
    return a.svg()


FACES = {p.name: {mood: lambda p=p, mood=mood: portrait(p, mood) for mood in p.moods} for p in CAST}
