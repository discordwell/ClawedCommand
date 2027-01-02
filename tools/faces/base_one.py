"""Radio portraits of the marine base staff."""

from dataclasses import dataclass
from functools import partial

from ink import Drawing, INK, MOUTH, PAPER
from officers import GAZE, Gaze, Skin, ear, nose


@dataclass(frozen=True)
class Features:
    eye_line: int
    iris: str
    nose: str


def canvas(ground, skin, eye_line, iris, profile):
    a = Drawing(ground)
    a.s = skin
    a.p = Features(eye_line, iris, profile)
    return a


def field_shirt(a, khaki=False):
    f, s = a.path, a.s
    cloth, shade, edge = (("#c09a5d", "#805338", "#f9d88c") if khaki else
                          ("#898848", "#4b4a2c", "#d4c867"))
    f("M-8 212 L-6 188 L34 168 L54 153 L140 151 L159 163 L207 185 V213Z", cloth, 7)
    f("M-4 204 L34 179 L56 186 L73 209Z M145 213 L162 178 L206 198 V213Z", shade)
    f("M35 169 L48 139 L137 136 L159 171 L124 209 L81 210Z", shade, 6)
    f("M53 117 L139 124 L139 171 L115 206 L95 205 L54 168Z", s.shade, 6)
    f("M56 127 L139 146 L136 176 L114 197 L91 191 L67 167 L75 183 L54 163Z")
    f("M82 186 L109 192 L126 186 L114 210 L96 211Z", "#e1c790" if khaki else shade, 4)
    f("M46 145 L56 156 L101 210 L76 210 L47 186 L24 190Z", cloth, 6)
    f("M45 152 L52 166 L44 173 L40 182 L30 185Z M51 177 L72 188 L61 185Z", edge)
    f("M46 184 L56 182 L62 189 L58 188 L72 201Z", shade)
    f("M145 150 L158 164 L171 190 L149 184 L128 211 L109 211 L140 168Z", cloth, 6)
    f("M151 162 L165 185 L152 180 L131 201Z M169 174 L199 186 L184 185Z", edge)
    f("M-4 186 L34 166 L31 180 L-4 200Z", cloth, 4)
    f("M-1 186 L29 171 L21 179 L5 187Z", edge)
    a.line("M32 190 L46 205 M160 190 L150 206", 4)


def head(a, outline):
    """Block in the shadow side and the three planes catching the key light."""
    f, s = a.path, a.s
    f(outline, s.base)
    a.clip("jaw", outline)
    f("M11 8 L121 17 L83 42 L73 56 L69 72 L58 82 L64 100 L82 114 L91 114 L81 124 L94 143 L90 152 L105 171 L146 175 L180 133 L182 197 L21 196Z", s.shade)
    f("M29 53 L61 78 L54 100 L68 123 L58 117 L66 139 L94 168 L113 188 L34 179Z", s.deep)
    f("M60 107 L78 117 L72 120 L79 132Z", s.base)
    f("M117 55 Q146 46 159 52 L166 75 L159 71 L154 65 L131 70 L137 64 L102 70Z", s.light)
    f("M174 102 L166 121 L157 132 L154 122 L141 116Z M89 124 L107 112 L99 123Z", s.light)
    f("M105 165 Q120 161 138 164 L127 170 L115 170Z", s.light)
    a.end()
    a.line(outline, 6.6)


def eyes(a, g, brow=INK, *, arch=0, lashes=False, folds=False, left=65, right=162):
    f, l, s = a.path, a.line, a.s
    for far in (False, True):
        x, y = (right, a.p.eye_line - 2) if far else (left, a.p.eye_line)
        a.group(f"translate({x} {y}) scale({-.77 if far else 1} 1)")
        f("M-6 -10 L6 -17 L40 -16 L49 -11 L45 8 L26 14 L5 7Z", s.shade)
        f("M-4 -7 Q18 -16 42 -7 L46 1 L37 10 L26 13 L10 9Z", s.deep)
        if folds:
            f("M3 6 Q26 19 44 6 L35 15 L22 20Z", s.shade)
            f("M5 8 Q23 17 40 9 Q25 22 5 8Z", s.deep)
            if not far:
                f("M-5 0 L-12 4 L0 3Z M-4 6 L-8 12 L2 8Z", s.deep)
        else:
            f("M11 10 Q27 16 39 8 Q29 19 11 10Z", s.shade)
        shape = g.upper + " " + g.lower
        f(shape, PAPER)
        a.clip(f"eye{int(far)}", shape)
        f(g.upper + " Q17 -7 3 3Z", "#dacec3")
        ix, iy = (23 - g.focus if far else 22 + g.focus), g.lift
        rx = g.radius * (1.12 if far else 1)
        a.oval(ix, iy, rx, g.radius + 1, a.p.iris, 2.8)
        a.oval(ix, iy - 1, rx * .64, g.radius * .74, INK)
        glint = -2 if iy == -1 else iy
        a.oval(ix + (-3 if far else 3), glint, 3.1 if far else 2.8, 2.7, "#fff")
        a.end()
        l(shape, 3.5)
        l(g.upper, 5 if lashes else 4.5)
        if lashes:
            f("M15 -9 L-6 -11 L-2 -6 L-9 -7 L5 2Z")
        if arch and not far:
            a.group(f"translate(0 {-arch}) rotate({-arch} 22 -16)")
        f(g.brow, brow, 1.5 if brow == INK else 3.1)
        if arch and not far:
            a.end()
        a.end()


def silver_crop(a):
    f = a.path
    f("M30 95 L21 77 L20 56 Q22 29 43 25 Q49 13 75 12 Q87 3 111 8 Q144 4 160 24 Q176 33 171 62 L158 50 L145 42 Q120 52 91 46 L81 42 L64 47 L56 66 L51 97 L43 107Z", "#959298", 6.6)
    f("M22 55 Q28 33 50 30 L43 42 L64 31 L54 44 L70 39 L60 57 L54 83 L44 99 L29 87Z", "#55505d")
    f("M28 50 Q32 30 57 23 L50 32 L68 24 L64 31 L85 18 L79 27 L98 19 L94 30 L68 37 L80 29 L46 43 L52 35Z", "#c7c2b9")
    f("M61 19 Q82 8 108 12 L98 18 L128 10 Q150 15 164 36 L146 27 L151 35 L130 29 L139 35 L105 39 L119 30 L85 39 L102 24 L81 29 L90 19Z", "#d7d2c7")
    f("M101 17 Q130 6 150 23 L131 19 L124 24 L114 24 L121 18 L95 24Z M147 25 L158 30 L166 44Z", PAPER)
    f("M26 65 L40 49 L37 60 L54 47 L44 73 L50 68 L43 91 L29 84Z", "#afabb0")
    f("M31 62 L46 47 L39 61 L43 59 L35 78Z", "#e0dacf")
    f("M29 78 L40 88 L45 76 L49 100 L39 96Z M53 50 L62 40 L58 47 L80 37 L75 43 L66 47 L55 66Z")
    f("M67 50 L80 44 L99 49 L142 45 L121 55 L86 51 L72 56Z", a.s.shade)


def storyteller_mouth(a, mood):
    f, s = a.path, a.s
    if mood == "angry":
        f("M85 157 Q94 130 123 131 L144 138 Q157 149 151 173 Q132 169 102 174 L88 171Z", MOUTH, 5)
        f("M90 154 L137 146 L149 156 L146 163 L117 159 L89 166Z")
        f("M93 147 L110 137 L139 140 L146 150 L135 148 L131 151 L108 151 L104 148 L93 152Z", PAPER)
        f("M100 168 Q111 156 124 161 Q136 155 144 168Z", "#e55c51")
        f("M89 171 L98 165 L103 168 Q124 165 144 168 L150 165 L149 172 L119 171 L101 174Z", PAPER, 3)
    elif mood == "uneasy":
        f("M93 159 Q96 139 118 139 Q143 138 149 160 L143 166 Q119 158 98 166Z", MOUTH, 4.5)
        f("M99 151 Q121 140 141 147 L143 153 Q122 149 100 156Z", PAPER)
        f("M104 168 Q124 163 139 168 L121 172Z", s.deep)
    elif mood == "glad":
        f("M82 132 Q117 142 155 129 Q149 163 122 169 Q98 168 82 132Z", MOUTH, 5)
        f("M88 135 Q119 142 151 133 L146 146 Q123 155 97 149Z", PAPER)
        f("M106 162 Q124 153 137 161 Q125 169 106 162Z", "#fa7968")
    else:
        f("M89 139 Q104 152 124 150 Q141 149 151 136 Q142 155 123 155 Q100 156 89 139Z")
        f("M107 160 Q122 163 137 157 L126 165 L115 165Z", s.deep)

    # The outer ends rise with the cheeks, leaving the lip visible.
    lift = {"calm": 3, "glad": 7, "uneasy": -2, "angry": 3}[mood]
    a.group(f"translate(0 {-lift})")
    f("M120 124 Q98 116 85 130 L76 142 L85 141 L81 146 Q106 147 120 138 Q131 145 149 142 L158 139 L151 137 L157 136 Q147 117 131 121Z", "#79747f", 4.8)
    f("M84 138 Q97 115 118 125 L108 132 L113 132 L94 140 L99 133Z M122 126 L133 122 Q146 122 151 135 L140 131 L145 137 L127 133Z", "#c9c4bd")
    f("M92 131 Q102 121 114 125 L105 126 L101 130 L102 127Z M126 125 Q140 118 148 131 L135 126 L138 130Z", PAPER)
    a.end()


def pete(mood):
    a = canvas("#d9a52b", Skin("#bc7347", "#894130", "#542432", "#ffb86e"), 94, "#81411e", "bulb")
    field_shirt(a)
    tilt = {"calm": 2, "angry": -4, "uneasy": 5, "glad": -3}[mood]
    a.group(f"rotate({tilt} 100 100)")
    f, s = a.path, a.s
    chin = ("L150 183 Q143 192 130 192 L101 191 L59 159" if mood == "angry" else
            "L149 172 Q141 182 127 183 L108 183 Q98 183 88 176 L57 155")
    head(a, f"M39 102 L32 60 Q43 21 105 22 Q166 24 170 70 L169 89 L175 108 Q177 133 164 153 {chin} L43 127Z")
    f("M57 105 L79 116 L98 114 L85 124 L73 143 L67 128 L72 124Z", s.shade)
    f("M62 110 L79 117 L87 117 L75 121Z M96 120 Q75 128 72 150 L81 135Z M151 119 L161 141 L159 127Z", s.deep)
    f("M161 146 Q170 133 170 116 L161 130 L164 131Z M72 114 L91 116 L100 112 L89 120Z", s.light)
    silver_crop(a)
    ear(a)
    if mood == "angry":
        f("M80 60 Q100 63 114 69 L141 57 L120 71 L116 88 L108 70Z M124 85 L129 69 L124 74Z", s.deep)
    elif mood == "uneasy":
        f("M81 62 Q112 46 148 58 L119 55Z M100 61 L122 57 L139 61 L119 60Z", s.shade)
    else:
        f("M76 56 Q103 63 145 54 Q115 65 76 56Z M92 65 L131 62 L108 67Z", s.shade)
    if mood == "calm":
        g = Gaze("M0 -3 Q17 -17 42 -3", "Q30 9 11 8 L4 5Z",
                 "M-5 -8 L0 -19 Q14 -26 28 -20 L41 -18 L44 -10 L19 -15 L6 -14Z", 8.9, 4, -2)
    elif mood == "uneasy":
        g = Gaze("M0 -1 Q17 -21 39 -10 L44 0", "Q34 17 13 12 Q4 9 0 -1Z",
                 GAZE["uneasy"].brow, 7, -4, 0)
    else:
        g = GAZE[mood]
    eyes(a, g, "#c7c2bb", arch={"calm": 6, "glad": 3}.get(mood, 0), folds=True)
    storyteller_mouth(a, mood)
    nose(a)
    a.end()
    return a.svg()


def patrol_cap(a, low=False):
    f, l = a.path, a.line
    cloth, dark, light = (("#656735", "#393d25", "#a5a753") if low else
                          ("#828241", "#484b28", "#c1bb5c"))
    if low:
        a.group("translate(-1 1) rotate(2 100 64)")
        crown = "M22 67 L18 45 L25 21 L53 10 L133 6 L161 14 L174 48 L171 62 L72 74Z"
    else:
        a.group("translate(0 -3) rotate(-8 100 66)")
        crown = "M21 59 L21 28 L33 16 L62 11 L139 13 L164 23 L172 53 L161 62 L68 69Z"
    f(crown, cloth, 7)
    f("M24 36 L40 25 L39 34 L63 21 L75 33 L106 24 L87 37 L105 38 L67 47 L69 57 L31 57Z", dark)
    f("M33 22 L58 14 L135 12 L155 19 L139 18 L147 25 L110 18 L72 20 L51 25 L55 20Z", light)
    f("M72 20 L87 23 L64 27 L71 38 L63 47 L60 31 L52 28 L63 26Z M135 16 L152 20 L161 33 L145 25Z", dark)
    f("M102 39 L114 31 L99 32 L136 22 L162 36 L167 46 L144 38 L148 34 L125 38 L131 32Z", light)
    f("M136 24 L152 30 L145 31Z M154 37 L162 39 L164 43Z", "#ebd475")
    l("M25 43 L69 50 Q117 38 169 44", 4.5)
    f("M25 45 L67 52 L69 66 L24 58Z", dark)
    f("M72 52 Q129 42 167 46 L162 53 L130 52 L141 49 L78 57Z", light)
    l("M69 50 L71 67", 4)
    for x, y in ((35, 33), (50, 38)):
        a.oval(x, y, 3.5, 3.4, INK)
        a.oval(x + .5, y + 2, 2, 1, light)
    # Dark underside and the turned lip of the peak.
    if low:
        f("M56 69 Q99 45 168 52 L196 66 Q184 81 145 75 Q97 68 73 81Z", "#292928", 6)
        f("M60 68 Q111 44 168 52 L196 66 Q118 55 73 75Z", cloth, 4.5)
        f("M93 62 Q133 50 168 55 L187 63 L147 57 L153 60Z", light)
        f("M22 56 L23 66 L60 71 L55 64Z", dark)
    else:
        f("M59 64 Q109 46 168 51 L193 62 Q184 74 147 71 Q102 66 76 76Z", "#262527", 6)
        f("M60 63 Q105 45 168 51 L193 62 Q130 53 75 69Z", cloth, 4.5)
        f("M84 62 Q132 48 168 54 L184 59 L146 55 L152 57Z", light)
        f("M143 53 L166 54 L176 57Z", "#ffee96")
    a.end()


def henderson():
    a = canvas("#7fb4e0", Skin("#f5b77f", "#c47250", "#863e33", "#ffe2a6"), 99, "#668997", "straight")
    field_shirt(a)
    a.group("rotate(2 100 100)")
    f, s = a.path, a.s
    head(a, "M40 112 L29 61 L151 37 L166 64 L170 86 L168 97 L172 111 L165 134 L162 150 L140 178 Q135 184 124 184 L111 184 L62 152 L48 128Z")
    f("M63 105 L82 116 L98 116 L84 124 L90 133 L96 158 L69 132Z M164 119 L156 132 L155 149 L164 133Z", s.shade)
    f("M60 104 L72 114 L88 120 L77 121 L82 132Z", s.deep)
    f("M61 73 L156 52 L165 65 L164 74 L135 71 L85 80 L70 91Z", s.shade)
    f("M25 86 L20 52 L74 45 L161 40 L170 71 L153 62 L87 69 L78 65 L61 75 L56 101 L48 109Z", "#cf8f32", 6)
    f("M23 58 L86 58 L71 66 L58 85 L50 104 L40 92Z", "#9f5929")
    f("M24 65 L41 70 L46 68 L57 75 L53 94 L46 84 L47 92 L29 83Z M131 57 L156 53 L165 66 L151 59Z", "#ffdf72")
    f("M28 68 L37 73 L35 69 L44 71 L51 79 L43 76 L44 81Z M54 78 L59 74 L56 85Z", "#fff4a6")
    f("M30 77 L36 84 L36 80 L43 89 L49 86 L48 102 L24 92Z", "#ac6028")
    f("M46 79 L52 85 L51 81 L56 87 L54 96Z", "#804624")
    ear(a)
    g = Gaze("M0 0 Q17 -5 42 -3", "Q35 12 13 9 L5 7Z",
             "M-5 -6 L0 -16 L6 -17 L32 -17 L41 -20 L43 -12 L35 -10 L10 -12Z", 8.3, 4, 0)
    eyes(a, g, "#dd983b", folds=True)
    f("M71 111 L83 115 L95 116 L85 120Z M142 112 L154 109 L149 114Z", s.deep)
    f("M71 91 Q89 85 107 91 L87 89Z M134 88 Q149 81 161 89 L149 86Z", s.deep)
    f("M90 149 L98 143 L123 144 L136 143 L144 148 L128 149 L103 148Z")
    f("M102 155 L134 153 L121 159 L111 159Z", s.shade)
    nose(a)
    patrol_cap(a)
    a.end()
    return a.svg()


def bell():
    a = canvas("#f08a24", Skin("#985336", "#6a332c", "#481f29", "#e79259"), 105, "#975029", "button")
    field_shirt(a)
    a.group("rotate(-3 100 100)")
    f, s = a.path, a.s
    head(a, "M38 107 L30 59 L155 39 L170 75 L169 98 L175 113 L168 128 L157 151 L135 177 Q129 184 116 184 L104 182 L68 158 L48 130Z")
    f("M53 100 L82 119 L103 116 L84 130 L88 146 L110 168 L123 177 L101 177 L58 139Z", s.shade)
    f("M60 109 L83 120 L95 119 L80 127 L83 139Z M171 115 L153 125 L151 139 L164 134Z", s.deep)
    f("M71 119 L93 121 L108 114 L94 127 L96 123Z M141 120 L171 110 L164 121 L150 127Z", s.light)
    f("M149 134 L155 124 L169 119 L150 150Z", s.shade)
    f("M54 62 L166 56 L168 81 L154 80 L119 88 L102 83 L71 91 L60 99Z", s.shade)
    f("M129 87 L147 77 L167 78 L165 86 L157 81Z", s.light)
    f("M58 134 L85 160 L106 177 L92 171 L66 149Z M68 123 L78 128 L83 140Z", s.base)
    f("M23 93 L19 58 L81 48 L67 77 L58 81 L53 108 L46 113Z M154 68 L169 66 L171 87Z", "#24202c", 6)
    f("M22 76 L44 82 L54 80 L52 93 L40 90 L36 92 L25 89Z", "#473847")
    f("M27 81 L44 85 L40 87 L48 91 L30 87Z", "#675263")
    a.group("translate(4 16) scale(.94 .9)")
    ear(a)
    f("M19 101 Q20 87 35 94 L27 93Z M33 122 L43 119 L39 123Z", s.light)
    a.end()
    g = Gaze("M0 -6 Q18 -14 43 -3", "Q34 13 13 9 L6 5Z",
             "M-6 -9 L3 -20 L14 -21 L43 -16 L44 -10 L13 -14Z", 8.4, 4, 0)
    eyes(a, g, lashes=True, left=63, right=163)
    f("M88 146 L108 139 L116 141 L123 139 L145 145 L129 157 L111 158Z", "#59222a")
    f("M94 147 L115 149 L141 146 L128 155 L111 155Z", "#bc5f48")
    f("M104 149 L126 150 L119 153 L111 153Z", "#f69d6c")
    f("M85 148 L89 143 L112 144 L119 145 L138 143 L146 146 L139 148 L114 150 L94 147Z")
    f("M106 159 Q123 161 136 154 L127 163 L113 163Z", s.deep)
    nose(a)
    f("M101 126 Q105 119 115 127 L106 126Z")
    patrol_cap(a, low=True)
    a.end()
    return a.svg()


def spectacles(a, wire=False):
    f, l = a.path, a.line
    if wire:
        frames = ((86, 98, 24, 22), (148, 96, 20.5, 21))
        arm = "M39 90 L62 95 M110 96 Q120 88 127 95"
        metal = "#d4bb91"
    else:
        frames = ((86, 99, 28.5, 27.5), (150, 97, 24, 26))
        arm = "M38 87 L58 94 M114 97 Q120 91 126 96"
        metal = "#667181"
    l(arm, 7)
    l(arm, 2, metal)
    for x, y, rx, ry in frames:
        a.group(f"translate({x} {y}) scale({rx/26} {ry/26})")
        rim = "M-26 0 A26 26 0 1 0 26 0 A26 26 0 1 0 -26 0Z"
        l(rim, 7 if wire else 5.8)
        if wire:
            l(rim, 2.5, metal)
            f("M-18 7 L-13 17 L-5 22 L-12 19Z M3 -27 Q17 -25 22 -15 L14 -20Z", PAPER)
        else:
            f("M-23 -14 Q-8 -34 14 -23 L-4 -24Z M7 25 L17 19 L23 14 L19 20Z", metal)
            f("M-21 -8 Q-16 -21 -3 -22 L-13 -12Z M15 16 L21 7 L19 14 L11 20Z", "#c0dfec")
            f("M-20 -12 Q-15 -21 -5 -21 L-11 -16Z", "#fff")
        a.end()


def dobbs():
    a = canvas("#1f6f78", Skin("#ffd1a8", "#e18a66", "#96434a", "#fff0cd"), 98, "#6a926e", "short")
    field_shirt(a)
    a.group("rotate(-4 100 100)")
    f, s = a.path, a.s
    head(a, "M39 100 L33 62 Q40 22 104 21 Q163 23 168 64 L170 91 L167 102 L170 114 Q168 134 154 154 L137 175 Q132 183 119 184 L107 183 Q99 181 89 172 L58 147 L47 127Z")
    f("M68 71 L91 66 Q109 65 125 50 L101 76 L87 74 L75 83Z M134 45 L158 61 L162 80Z", s.shade)
    # A combed wave and a cowlick at the part.
    f("M33 101 L18 77 L21 55 L14 61 Q18 31 55 19 L49 14 L74 15 Q99 1 125 14 L142 8 L137 20 Q170 24 176 55 L181 69 L172 65 L168 86 L160 62 Q141 57 130 40 Q117 53 97 59 L102 52 Q82 63 65 65 L57 82 L53 106Z", "#b44c23", 6.6)
    f("M22 70 L38 51 L37 62 L80 41 L66 55 L109 43 L91 55 L62 65 L55 88 L42 100Z M128 35 L148 55 L146 47 L166 62 L169 79 L153 60 L133 50Z", "#692429")
    f("M24 49 Q41 23 84 21 L76 28 Q94 16 121 21 L94 30 L101 31 L65 46 L76 35 L43 48 L55 37Z M132 25 Q162 22 172 56 L161 47 L165 56 L149 37 L151 44Z", "#e8762e")
    f("M62 53 Q108 38 119 25 L108 41 L119 37 Q111 49 97 52 L103 45Z M29 67 L50 62 L48 71 L55 68 L50 87Z", "#d76127")
    f("M73 26 Q87 11 117 18 L100 22 L106 23 L89 27 L94 22Z M117 27 L129 18 L128 26 L121 32 L122 29 L100 40Z M141 27 Q156 27 165 43 L152 34 L154 39Z", "#ffa543")
    f("M122 23 L134 15 L130 22Z M150 30 L157 33 L160 37Z", "#ffdd7f")
    f("M31 78 L51 91 L54 75 L56 97 L45 105Z M93 57 Q117 47 127 32 L119 47Z")
    a.group("translate(-2 1) scale(1.03 1)")
    ear(a)
    a.end()
    g = Gaze(GAZE["bright"].upper, GAZE["bright"].lower,
             "M0 -17 L4 -29 L21 -34 L41 -32 L43 -27 L24 -27 L9 -24Z", 9.5, 4, -1)
    eyes(a, g, "#a63d1b", left=64, right=165)
    f("M99 139 L116 141 L135 139 L141 144 L121 144 L110 143 L96 145Z")
    f("M105 149 Q118 151 133 147 L124 154 L114 154Z", s.shade)
    nose(a)
    for x, y, r in ((65, 123, 2.6), (74, 129, 2.3), (83, 133, 2.7), (91, 128, 2.3),
                    (99, 133, 1.6), (76, 136, 1.5), (80, 119, 1.9), (99, 119, 2),
                    (112, 113, 2.3), (122, 111, 1.8), (144, 126, 2.2), (151, 132, 1.9),
                    (158, 126, 2.6), (146, 117, 1.7), (162, 119, 1.6)):
        a.oval(x, y, r, .87 * r, "#aa4627")
    spectacles(a)
    a.end()
    return a.svg()


def lusk():
    a = canvas("#6b4a9c", Skin("#844833", "#5b2a29", "#371d2a", "#cf8055"), 92, "#874326", "bulb")
    f, s = a.path, a.s
    f("M-8 213 L-4 188 Q20 168 59 161 L144 157 Q179 169 205 187 V213Z", "#302e3d", 7)
    f("M-4 204 L35 179 L73 205Z M129 206 L143 168 L159 173 L169 202Z")
    f("M17 179 L51 165 L37 178 L23 187 L27 181Z M154 166 L194 184 L174 180 L177 186Z", "#575568")
    f("M46 147 L136 147 L146 185 L129 207 L64 198 L44 180Z", "#23222e", 6)
    f("M51 152 Q74 180 142 169 L144 180 L87 189 L53 174Z")
    f("M90 176 L128 174 L125 199 L92 198Z", PAPER, 4)
    f("M93 178 L125 177 L124 186 L101 185 L97 196 L94 196Z", "#b6bbc7")
    a.group("rotate(3 100 100)")
    head(a, "M35 108 L28 66 Q28 23 76 12 Q103 5 133 16 Q165 28 169 65 L169 84 L166 96 L172 110 Q174 137 149 160 L132 174 Q124 180 107 177 L93 173 Q58 157 45 125Z")
    f("M35 69 Q39 24 92 14 L112 13 Q77 27 69 52 L58 51 L45 88Z", s.shade)
    f("M96 27 Q134 8 155 45 L139 37 L144 46 L129 37 L106 38 L113 32Z", s.light)
    f("M72 51 Q105 43 139 50 L112 48 L92 52Z M88 56 L128 53 L105 58Z", s.shade)
    f("M66 111 L84 121 L94 117 L82 128 L91 147 L110 163 L131 164 L114 173 L94 167 L73 149Z", s.shade)
    f("M92 121 L81 137 L79 146 L79 135Z M147 122 L153 136 L152 128Z", s.deep)
    f("M84 124 L102 115 L96 123 L85 131Z M145 122 L167 109 L163 125 L154 132Z", s.light)
    f("M24 95 Q15 86 18 74 Q13 58 25 49 Q27 38 39 38 Q46 32 52 37 L49 44 Q59 45 56 54 L51 64 L53 72 L48 97Z", "#a6a3a5", 6)
    f("M19 73 L29 66 L36 70 L49 59 L46 76 L49 75 L44 90 L24 85Z", "#575463")
    f("M21 66 L26 51 L30 53 L32 45 L47 39 L41 50 L48 47 L51 53 L42 63 L44 53 L34 64 L35 58Z", "#f1eada")
    f("M157 33 Q169 33 170 45 L174 53 L170 76 L165 56Z", "#bab4b1", 5.5)
    f("M163 40 L168 45 L169 56Z", PAPER)
    a.group("translate(0 -5)")
    ear(a)
    f("M19 104 Q18 85 36 93 L26 94Z M33 121 L44 119 L40 123Z", s.light)
    a.end()
    g = Gaze("M0 -4 Q19 -18 41 -5 L43 0", "Q34 10 12 9 Q4 7 0 -4Z",
             "M-6 -12 L-1 -23 L9 -27 L29 -27 L42 -24 L42 -18 L10 -20Z", 8.8, 4, -1)
    eyes(a, g, "#e2d8c7", arch=1, folds=True, left=63, right=164)
    f("M86 132 Q106 148 145 132 L142 139 Q111 156 89 138 L85 140Z")
    f("M98 147 Q114 153 135 145 L124 154 L110 155Z", s.deep)
    f("M104 148 L125 147 L115 151Z M103 160 L132 158 L122 164 L112 164Z", s.light)
    nose(a)
    spectacles(a, wire=True)
    a.end()
    return a.svg()


def pruitt():
    a = canvas("#a8492c", Skin("#eca475", "#b76144", "#793733", "#ffda99"), 89, "#62818a", "broken")
    field_shirt(a, khaki=True)
    a.group("rotate(-2 100 100)")
    f, s = a.path, a.s
    head(a, "M39 110 L34 64 Q37 13 91 10 Q140 5 159 35 L168 57 L167 73 L173 88 L169 96 L175 108 L168 129 L167 149 L144 177 Q139 184 130 184 L102 184 L88 180 L56 154 L47 127Z")
    f("M41 64 Q50 18 105 14 L85 24 L63 49 L59 71Z", s.shade)
    f("M88 27 Q133 4 154 37 L140 32 L144 37 L120 30 L99 34 L107 29Z", s.light)
    f("M73 43 Q87 35 111 39 L145 42 L116 43 L90 41Z M84 48 L102 46 L136 49 L112 51Z M143 55 L158 47 L148 54Z", s.shade)
    f("M58 104 L83 114 L103 107 L85 121 L78 136 L91 158 L106 174 L80 163 L58 140Z", s.shade)
    f("M59 102 L80 113 L96 111 L76 119 L82 132Z M67 130 L83 147 L81 157 L72 142Z M159 120 L170 107 L165 126 L164 141Z", s.deep)
    f("M88 118 L105 109 L89 128 L83 145 L76 154 L83 129Z M148 116 L158 131 L156 139Z", s.deep)
    f("M146 161 L155 150 L161 141 L159 151 L147 165Z M110 168 L138 166 L130 175 L115 173Z", s.light)
    # Swept back temples leave the top of the head bare.
    f("M31 109 L19 84 L22 60 L17 57 L31 47 L27 37 L45 39 L58 30 L56 45 L68 43 L57 62 L60 72 L52 108 L44 119Z", "#a39b98", 6.3)
    f("M25 63 L35 71 L54 59 L46 78 L54 73 L48 103 L34 95Z", "#625561")
    f("M33 44 L45 47 L54 38 L50 51 L61 46 L51 59 L51 54 L33 66 L42 53Z M43 82 L54 76 L47 91Z", "#e3dcd1")
    f("M159 36 L173 46 L177 58 L173 59 L174 75 L166 69Z", "#d6d2cb", 5.5)
    f("M165 46 L172 51 L169 51 L172 61Z", PAPER)
    a.group("translate(33 90) rotate(-18)")
    f("M-6 30 V-64 Q0 -68 6 -64 V30 L0 45Z", "#e19424", 4.8)
    f("M0 -48 L4 -49 L4 30 L1 34Z", "#ffec76")
    f("M-6 -57 L-6 -64 Q0 -69 6 -64 V-57Z", "#f68675", 3.5)
    f("M-6 -57 H6 V-48 H-6Z", "#9da5af", 3)
    f("M0 -55 H4 V-50 H0Z", PAPER)
    a.end()
    a.group("translate(-4 -6) scale(1.08 1.08)")
    ear(a)
    a.end()
    g = Gaze("M0 -4 Q20 -10 43 -2", "Q28 11 11 7 L5 4Z",
             "M-6 -8 L-1 -20 L6 -19 L13 -23 L29 -16 L42 -12 L45 -5 L34 -6 L11 -13Z", 8.4, 5, 0)
    eyes(a, g, "#c4bdb6", arch=6, folds=True)
    f("M110 56 L118 78 L111 69Z M121 78 L126 56 L128 63Z M68 69 L70 54 L65 62Z", s.deep)
    f("M84 103 L102 100 L95 104Z M140 101 L158 103 L150 105Z", s.deep)
    f("M98 152 L109 146 L123 141 L141 149 L145 155 L125 152 L112 154Z")
    f("M104 160 L126 157 L141 160 L125 164Z", s.deep)
    f("M120 120 Q99 109 85 130 L76 151 L84 148 L82 163 L96 156 L97 162 L108 147 L118 146 L122 140 L125 145 L136 146 L144 157 L146 151 L159 159 L155 147 L162 149 Q158 125 140 117 Q129 114 120 120Z", "#817983", 5)
    f("M84 145 Q96 109 119 123 L115 140 L112 133 L102 145 L104 136 L89 155 L92 138Z M121 124 Q144 110 156 144 L146 137 L150 148 L133 134 L137 141 L126 138Z", "#c6c2bf")
    f("M92 137 Q105 115 116 123 L105 126 L101 135 L102 129Z M125 123 Q140 114 151 135 L140 128 L141 133Z", PAPER)
    nose(a)
    a.end()
    return a.svg()


def coat(a):
    f, s = a.path, a.s
    f("M-7 209 L0 188 L54 159 L135 152 L173 170 L205 193 L209 212Z", "#e6e7e6", 7)
    f("M-5 207 L44 178 L112 205Z M134 185 L156 171 L205 198 L175 192 L192 208 L133 209Z", "#929aae")
    f("M44 159 L68 136 L137 146 L158 166 L134 209 H65Z", "#4c84c0", 6)
    f("M59 149 L145 160 L138 190 L110 195 L83 189 L88 197 L74 191 L71 209 L48 175Z", "#214672")
    f("M50 130 L132 128 L130 171 Q108 199 68 170Z", s.shade, 5)
    f("M54 139 L135 143 L130 176 L105 183 L73 162 L78 171 L62 160Z")
    f("M58 141 L92 213 H68 L40 183 L48 177 L29 175Z", "#e9ebeb", 5)
    f("M56 151 L56 172 L42 172Z M55 179 L80 201 L66 194Z", "#9198ae")
    f("M138 146 L169 175 L150 177 L158 187 L129 211 L111 210Z", PAPER, 5)
    f("M142 158 L144 178 L149 186 L122 205Z", "#abb5c5")
    f("M163 170 L202 193 L179 184 L176 188Z", "#fff")


def braid(a, transform, links):
    """Alternate the overlapping locks along a plait."""
    f = a.path
    a.group(transform)
    for i in reversed(range(links)):
        side = 1 if i % 2 else -1
        a.group(f"translate(0 {i*13}) scale({side} 1)")
        f("M-9 -7 Q12 -12 13 3 Q15 11 2 20 L-10 12 L-12 6Z", "#292333", 5.5)
        f("M-8 3 L-7 12 L2 18 L8 13 L1 14Z")
        f("M-7 0 Q9 -5 10 6 L7 4 L8 12 L3 8 L2 11Z", "#55445c")
        f("M-3 0 L4 -1 L8 5Z", "#92758b")
        a.end()
    a.end()


def amari():
    a = canvas("#8fd9b6", Skin("#bc7147", "#813a2f", "#50232c", "#ffb76e"), 96, "#8c4522", "button")
    f, s = a.path, a.s
    f("M23 75 L53 79 L49 172 L26 175Z")
    braid(a, "translate(165 64) rotate(-6)", 10)
    braid(a, "translate(22 71) rotate(2)", 10)
    coat(a)
    braid(a, "translate(46 103) rotate(-4) scale(1.08 1.18)", 7)
    a.group("rotate(4 100 100)")
    head(a, "M42 109 L34 66 Q36 28 107 25 Q160 22 171 70 L171 82 L168 96 L173 108 Q171 124 156 145 L134 170 Q126 179 115 178 Q105 178 96 171 L65 149 L48 126Z")
    f("M60 105 L92 121 L83 129 L89 145 L109 167 L129 170 L117 175 L96 166 L68 141Z", s.shade)
    f("M64 111 L89 117 L102 110 L92 119 L78 122Z", s.base)
    f("M73 71 L82 59 L115 44 L142 45 L156 70 L136 54 L117 57 L127 52 L94 63Z", s.shade)
    f("M35 128 Q10 121 16 90 Q8 75 18 56 Q15 35 39 26 Q48 10 71 13 Q90 1 110 9 Q129 4 143 17 Q161 17 168 36 Q185 50 174 84 L165 78 L155 60 Q142 55 135 39 Q127 50 105 53 L110 49 L83 58 L65 67 L56 88 L49 118Z", "#231e2d", 6.7)
    f("M14 93 Q43 58 65 61 L56 80 L49 111 L41 102 L35 112Z M86 53 Q116 47 134 25 L133 40 L116 51Z")
    # Ridges of the braids curve back from the part.
    f("M17 73 Q23 23 110 9 Q42 26 31 61Z M39 83 Q36 29 131 15 Q57 34 55 69Z M94 57 Q76 43 124 26 Q97 42 103 49Z M132 21 Q164 24 172 60 L160 50 Q155 30 132 21Z")
    f("M22 60 Q24 38 57 24 L44 36 L49 34 L33 49 L37 40Z M35 66 Q46 25 101 16 L71 30 L82 28 L58 44 L60 35Z M56 67 Q58 42 100 30 L81 42 L87 42 L65 56 L72 45Z", "#46394d")
    f("M74 17 Q86 8 105 12 L88 15 L92 16 L62 29Z M88 31 Q110 9 134 17 L122 19 L126 22 L109 25 L114 20Z M99 46 Q107 31 128 27 L124 33 L119 33 L119 36Z M137 25 Q154 31 159 56 L151 46 L152 51 L142 38 L147 39Z M150 23 Q169 31 173 54 L162 40 L164 45Z", "#635269")
    f("M113 16 L129 16 L116 19 L106 22Z M140 26 L149 32 L151 37Z M158 30 L164 35 L165 39Z", "#af8a91")
    a.group("translate(8 15) scale(.89 .87)")
    ear(a)
    f("M20 99 Q22 86 36 94 L27 93Z", s.light)
    a.end()
    eyes(a, GAZE["bright"], arch=3, lashes=True)
    f("M90 136 L109 133 L116 135 L123 132 L144 132 Q136 149 119 151 Q103 151 90 136Z", "#803431")
    f("M96 140 L120 142 L140 136 L129 147 L114 149Z", "#ce6655")
    f("M86 132 Q108 145 148 128 Q139 141 119 142 L101 141 L90 137 L86 140Z")
    f("M84 141 L84 131 L92 130 L86 133Z M146 127 L151 131 L148 125Z M103 152 L132 150 L119 156Z", s.deep)
    f("M106 143 L124 143 L117 146Z", "#ffae7d")
    nose(a)
    a.end()
    return a.svg()


def toque(a):
    f, l = a.path, a.line
    f("M35 67 Q6 61 10 34 Q13 13 39 16 Q51 -4 86 10 Q111 -5 137 12 Q163 10 171 28 Q191 38 175 63 L157 72Z", PAPER, 7)
    f("M14 31 Q15 43 26 44 L27 34 L34 46 L60 53 L53 34 L66 45 L82 48 L86 36 L91 46 L109 45 L130 25 L125 45 L148 42 L157 29 L156 45 L177 39 L171 61 L40 65 Q8 55 14 31Z", "#c5c6ce")
    f("M17 42 L27 51 L44 56 L36 44 L66 57 L63 47 L90 52 L122 42 L116 51 L142 46 L141 50 L170 44 L160 60 L43 64Z", "#878ca0")
    f("M46 26 Q51 9 82 14 L64 16 L70 19Z M93 16 Q119 -2 142 24 L120 15 L125 22Z M145 17 L159 21 L166 31Z", "#fff")
    f("M23 29 Q28 17 39 17 L35 28 L35 22Z M75 22 Q75 12 87 9 L96 8 L86 13Z M131 12 Q142 13 147 26 L139 17Z M165 26 L171 39 L172 29Z")
    f("M41 33 L57 55 L49 55Z M69 26 Q68 40 80 54 L73 53Z M113 27 L108 54 L103 55Z M153 29 L141 54 L146 52Z", "#73798e")
    f("M31 59 Q96 39 174 49 L171 72 Q107 63 39 85Z", "#edece7", 5.7)
    f("M35 61 L64 55 L55 60 L85 54 L67 64 L88 65 L41 80Z", "#9ca0b0")
    f("M74 59 Q120 45 171 52 L170 62 L155 57 L160 61 L119 57 L123 55Z", "#fff")
    l("M40 74 Q107 55 168 66", 3, "#85879b")


def tran():
    a = canvas("#d9402f", Skin("#f6ac70", "#c56a44", "#863631", "#ffe29b"), 106, "#854021", "button")
    f, s = a.path, a.s
    f("M-5 189 L44 160 L60 149 L142 151 L158 165 L205 185 V210 H-5Z", "#ecece8", 7)
    f("M-5 209 L31 176 L82 185 L90 210Z M151 180 L175 186 L196 210 L147 209Z", "#939bac")
    f("M39 148 L140 140 L155 167 L149 193 L105 201 L49 184Z", s.deep, 5)
    f("M48 149 L126 187 L128 211 L66 210 L43 191 L36 165Z", "#c5cad3", 6)
    f("M49 163 L83 183 L58 181 L44 170Z", PAPER)
    f("M153 152 L162 186 L110 209 L69 209 L78 192 L139 174Z", PAPER, 6)
    f("M160 175 L151 187 L100 206 L80 205 L82 195 L95 201Z", "#c4c6d0")
    a.oval(135, 188, 4.5, 4.5, INK)
    a.group("rotate(-2 100 100)")
    head(a, "M34 106 L25 71 L157 47 L172 79 L170 98 Q184 113 176 136 Q170 154 145 175 Q136 185 118 186 L99 184 Q65 174 45 144Z")
    f("M54 78 L159 58 L172 82 L158 80 L129 83 L136 77 L99 85 L77 85 L66 101Z", s.shade)
    f("M21 100 L18 61 L141 38 L171 60 L174 90 L161 80 L149 67 L126 70 L132 66 L88 77 L92 70 L65 84 L55 108 L45 121Z", "#28232c", 6)
    f("M28 82 L46 90 L57 76 L56 91 L49 104 L39 94 L27 97Z M142 65 L159 71 L165 79Z", "#494252")
    f("M25 89 L42 94 L51 91 L47 113 L30 101Z")
    a.group("translate(-3 10)")
    ear(a)
    a.end()
    f("M56 125 L76 115 L96 123 L82 133 L85 149 L103 169 L123 177 L97 176 L73 162Z", s.shade)
    f("M60 127 L76 118 L101 116 L90 126 L76 125Z M146 117 L167 109 L174 122 L157 120Z", s.base)
    f("M73 127 L92 120 L88 127Z M150 119 L170 114 L175 122 L163 129 L163 123Z", s.light)
    g = Gaze("M0 -1 Q19 -17 42 -3", "Q32 0 12 6 L3 4Z",
             "M-5 -10 Q3 -24 19 -24 L41 -18 L44 -10 Q12 -21 -5 -10Z", 8.3, 3, -3)
    eyes(a, g, left=63, right=164)
    f("M53 113 L63 108 L66 112Z M59 119 L69 113 L77 115Z M72 116 L83 119 L96 115 L86 121Z M153 116 L163 112 L169 117 L161 115Z", s.deep)
    f("M77 128 Q111 149 156 126 Q151 162 121 169 Q94 169 77 128Z", MOUTH, 5.2)
    f("M84 133 Q116 150 151 131 L143 145 Q116 155 94 146Z", PAPER)
    f("M103 161 Q122 152 137 160 Q122 171 103 161Z", "#f77461")
    f("M108 161 L117 158 L124 159Z", "#ffae79")
    f("M72 140 L73 130 L80 124 L89 126 L79 129Z M146 124 L156 121 L162 133 L155 127Z")
    f("M74 149 L68 137 L65 140Z M148 160 L162 141 L154 157Z M102 171 L121 174 L135 170 L125 178Z", s.deep)
    nose(a)
    toque(a)
    a.end()
    return a.svg()


def gym_shirt(a):
    f, s = a.path, a.s
    f("M-6 173 L55 150 L144 148 L207 171 V210 H-6Z", "#9296a3", 7)
    f("M-6 193 L50 161 L75 209 L43 202 L30 189 L14 198 L23 187Z M105 209 L158 174 L175 182 L163 198 L185 195 L199 208Z", "#555568")
    f("M52 149 L149 149 L153 183 Q124 218 63 187Z", "#c1c2c3", 5)
    f("M38 106 L150 118 L151 176 Q124 207 54 179 L37 165Z", s.shade, 6)
    f("M45 121 L151 136 L145 167 L133 179 L102 184 L75 166 L87 180 L58 165Z", s.deep)
    f("M60 145 L100 169 L149 146 L146 163 L129 177 L102 180 L86 170Z")
    f("M55 147 L66 166 L81 182 L52 173Z M135 177 L149 169 L135 184 L112 189Z", s.base)
    # Two ends of a towel folded over the shoulders.
    for transform in ("translate(26 174) rotate(16)", "translate(165 174) scale(-1 1) rotate(17)"):
        a.group(transform)
        f("M-17 52 L-15 -10 Q-15 -34 16 -44 L22 -24 L17 -5 L24 8 L21 49Z", "#e8e7df", 6)
        f("M-11 -5 Q-10 -31 17 -37 L8 -25 L14 -26 L4 -13 L3 10 L-5 -3 L-10 20Z", "#a4abba")
        f("M9 -6 L20 10 L17 43 L5 38 L9 21 L4 15Z", "#c2c6cd")
        f("M-9 -10 L-4 -21 L0 -20 L8 -30 L0 -12 L-4 -16Z M12 1 L18 9 L16 20Z", "#fff")
        f("M-13 8 L-4 13 L4 12 L19 15 L19 21 L3 17 L-4 18 L-13 14Z", "#587594")
        a.end()


def dunn():
    a = canvas("#4c6ea8", Skin("#ffcca3", "#db8969", "#964c48", "#ffefc0"), 88, "#778e75", "short")
    gym_shirt(a)
    a.group("rotate(2 100 100)")
    f, s = a.path, a.s
    head(a, "M34 100 L28 55 L47 23 L148 21 L170 44 L173 71 L169 86 L176 102 L174 142 L150 168 L138 172 L95 171 L57 150 L41 121Z")
    f("M57 102 L75 113 L96 109 L85 119 L95 141 L107 157 L145 158 L156 143 L168 135 L150 165 L137 169 L95 166 L62 146Z", s.shade)
    f("M91 131 L110 151 L141 150 L157 134 L145 160 L110 162 L98 153Z", s.base)
    f("M109 153 L122 150 L125 154 L130 151 L144 152 L137 158 L118 159Z M148 111 L173 99 L167 111 L155 119Z", s.light)
    f("M69 126 L76 138 L89 150 L75 144Z", s.deep)
    f("M52 65 L55 44 L84 39 L124 47 L160 37 L161 47 L121 54 L80 49 L65 58Z", s.shade)
    f("M27 86 L22 58 L27 34 L50 16 L77 10 L128 9 L154 16 L170 29 L175 52 L171 66 L158 43 L127 48 L78 43 L62 50 L58 71 L51 74 L47 100Z", "#563323", 6.8)
    f("M23 57 L31 40 L47 34 L67 43 L58 52 L53 74 L43 89 L26 83Z", "#86513b")
    f("M27 52 L49 39 L62 46 L53 51 L57 53 L46 58 L41 74 L29 77Z", "#b47554")
    f("M31 37 L58 24 L53 30 L91 26 L81 31 L115 30 L111 35 L149 29 L167 39 L157 32 L169 49 L155 40 L128 47 L79 41 L68 44 L47 34Z", "#372126")
    f("M43 26 L66 15 L101 13 L95 17 L121 12 L145 17 L164 29 L145 24 L148 28 L122 21 L126 25 L97 22 L72 24 L78 19Z", "#80503a")
    f("M119 16 L135 14 L150 21 L140 20 L143 24Z M154 23 L165 30 L159 29Z", "#bb8053")
    f("M26 69 L34 78 L44 76 L50 67 L46 94 L27 87Z M45 34 L59 39 L64 37 L68 42 L75 39 L67 47Z")
    f("M29 53 L39 45 L36 51 L46 44 L44 48 L50 46 L41 55 L43 50 L34 56 L36 52Z M40 66 L54 53 L50 61 L53 60 L48 68 L48 63Z", "#8f543b")
    f("M81 39 L79 33 L87 40 L88 35 L96 41 L113 45 L92 43Z M132 45 L139 38 L138 42 L148 35 L146 42Z")
    a.group("translate(-4 -8) scale(1.07 1.02)")
    ear(a)
    a.end()
    g = Gaze("M0 -5 Q18 -12 43 -4", "Q38 12 16 10 Q6 9 0 -5Z",
             "M-6 -13 L3 -24 L22 -25 L41 -23 L44 -15 L32 -14 L13 -17Z", 8.3, 3, 0)
    eyes(a, g, "#502820", arch=-2)
    f("M60 77 L78 73 L102 77 L82 76Z M136 75 L156 71 L165 76 L156 74Z", s.deep)
    f("M93 136 L101 130 L115 129 L134 130 L141 137 L126 136 L110 138 L98 136Z", MOUTH, 4)
    f("M100 131 L132 131 L128 134 L104 134Z", PAPER)
    f("M103 143 L134 141 L129 146 L115 148Z", s.shade)
    nose(a)
    a.end()
    return a.svg()


FACES = {
    "pete": {mood: partial(pete, mood) for mood in ("calm", "uneasy", "glad")},
    "henderson": {"calm": henderson},
    "dobbs": {"calm": dobbs},
    "bell": {"calm": bell},
    "pruitt": {"calm": pruitt},
    "amari": {"calm": amari},
    "lusk": {"calm": lusk},
    "tran": {"calm": tran},
    "dunn": {"calm": dunn},
}
