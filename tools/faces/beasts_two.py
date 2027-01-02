"""Radio portraits of the junkyard court and the field troops."""

from functools import partial

from ink import INK, MOUTH, PAPER, Drawing


# From the outer corner to the nose, in a space 44 units wide.
LIDS = {
    "swagger": ("M0 -10 Q19 -8 44 -2", "Q36 13 18 12 Q5 10 0 -10Z"),
    "angry": ("M0 -15 Q19 -10 44 2", "Q30 18 12 11 Q2 5 0 -15Z"),
    "uneasy": ("M0 2 Q9 -18 36 -13 L44 -3", "Q44 13 26 15 Q6 16 0 2Z"),
    "glad": ("M0 1 Q13 -24 36 -11 L44 -3", "Q22 1 11 7Z"),
    "quick": ("M0 -9 Q22 -16 44 -1", "Q37 18 21 16 Q8 14 0 -9Z"),
    "glee": ("M0 0 Q10 -23 33 -16 L44 -7", "Q23 0 12 9 L3 5Z"),
    "wild": ("M0 0 Q0 -19 21 -20 Q41 -21 44 -1", "Q43 18 24 19 Q3 19 0 0Z"),
    "pluck": ("M0 -6 Q12 -14 30 -8 L44 -1", "Q40 11 23 13 Q5 14 0 -6Z"),
    "strict": ("M0 -8 Q14 -10 44 0", "Q35 12 17 11 Q6 9 0 -8Z"),
    "panic": ("M0 -2 Q1 -21 21 -22 Q42 -23 44 0", "Q44 20 25 21 Q3 21 0 -2Z"),
}


def pose(a, tilt=0):
    angle = tilt + {"calm": 0, "angry": -3, "uneasy": 4, "glad": -4}[a.m]
    a.group(f"rotate({angle} 100 100)")


def eye(a, x, y, sx, sy, lid, iris, pupil, white=PAPER):
    """Mirror the far eye, keeping the catchlight on the sunward side."""
    f, l = a.path, a.line
    a.group(f"translate({x} {y}) scale({sx} {sy})")
    top, bottom = LIDS[lid]
    shape = top + bottom
    f(shape, white)
    a.clip("near" if sx > 0 else "far", shape)
    shade = "#d2c2b1" if white == PAPER else "#e28a18"
    if lid in ("wild", "panic", "uneasy"):
        f(top + " L44 4 Q23 -15 0 -2Z", shade)
    else:
        f(top + " L44 5 Q25 -6 0 0Z", shade)
    cx, cy, r = pupil
    sign = 1 if sx > 0 else -1
    if iris == "glow":
        a.oval(cx, cy, r, r+5, "#ffed2c")
        a.oval(cx+sign, cy, r*.49, r*.85, "#fffdb4")
    else:
        a.oval(cx, cy, r, r+1, iris, 2.8)
        a.oval(cx, cy-1, r*.68, r*.8, INK)
        glint = 1 if lid in ("strict", "angry") else cy-r*.22
        a.oval(cx+sign*r*.32, glint, 3.2 if sx < 0 else 2.9, 2.8, "#fff")
    a.end()
    l(shape, 3.8)
    l(top, 5)
    a.end()


def stud(a, x, y, size=5):
    a.oval(x, y, size, size, "#555565", 3.5)
    a.oval(x+1, y-1.5, size*.55, size*.4, "#e6e3d5")


def exhaust(a):
    f = a.path
    f("M13 89 Q20 81 9 71 Q0 64 8 52 Q13 46 7 42 C-1 39 -1 19 10 18 Q15 2 30 12 Q42 12 40 27 Q45 42 29 46 Q31 55 20 60 Q14 66 21 75 L19 89Z", "#49424a", 4)
    f("M6 33 Q3 22 13 22 Q18 10 27 16 Q39 15 37 29 L29 23 L30 30 L23 26 L16 35 L14 29Z M10 61 L17 56 L13 68Z", "#8d8581")
    f("M19 19 L24 15 L32 18 L26 18Z", "#c9bdb1")
    f("M9 165 L6 93 L26 90 L36 156Z", "#5e6072", 6)
    f("M11 108 L22 106 L24 134 L13 141Z", "#b9c3c8")
    f("M3 88 L28 85 L30 101 L25 106 L7 108 L3 103Z", "#999ca7", 5)
    f("M8 91 L12 102 L21 101 L19 92Z")
    f("M22 90 L27 89 L29 99 L25 101Z", PAPER)
    a.oval(16, 88, 13, 5, "#292633", 3.7)


def plate(a):
    f, l = a.path, a.line
    f("M-8 212 L-5 167 Q9 134 53 139 L165 145 L205 173 V211Z", "#505060", 7)
    f("M-4 169 L15 155 L44 147 L32 165 L59 185 L49 202 L32 187 L-4 181Z", "#9fa2b1")
    f("M5 169 L23 155 L35 154 L18 161Z M34 165 L57 180 L47 183Z", "#e8e6dd")
    f("M-4 186 L26 191 L35 207 L8 197Z M161 171 L174 154 L204 177 L189 172 L190 191Z")
    l("M35 166 L56 181 L52 199 M24 190 L17 201", 4)
    stud(a, 19, 177)
    f("M41 156 L67 144 L172 142 L183 166 L170 196 L139 213 H90 L58 198Z", "#777a89", 6.5)
    f("M49 162 L75 173 L99 202 L76 198 L57 185Z M151 163 L175 153 L177 168 L155 188Z", "#c6c9cc")
    f("M64 150 L172 147 L161 172 L135 192 L101 195 L79 181Z")
    f("M80 188 L116 181 L153 179 L157 197 L145 211 L84 211Z", "#abafbc", 5)
    stud(a, 69, 180, 4)
    f("M85 191 L104 195 L115 188 L118 208 H92Z", "#616173")
    f("M117 186 L149 182 L151 191 L141 187 L141 192 L122 191Z", PAPER)
    l("M163 184 L164 189", 4)


def fork(a, x, y, turn, scale):
    a.group(f"translate({x} {y}) rotate({turn}) scale({scale})")
    f = a.path
    f("M-6 41 L-6 25 L-15 18 L-19 1 L-12 2 L-8 14 L-5 14 L-4 -2 L3 -2 L5 14 L9 13 L12 0 L18 1 L15 19 L7 26 L6 42Z", "#e4a13b", 4.8)
    f("M-12 15 L-6 20 L10 16 L2 24 L-1 35 L-3 23Z", "#965027")
    f("M-1 0 L3 15 L-2 15Z M14 3 L14 17 L6 20 L10 16Z M-15 4 L-11 15 L-14 13Z", "#fff49a")
    a.end()


def crown(a):
    f, l = a.path, a.line
    f("M35 79 Q38 32 88 19 Q146 10 171 64 L141 70Z", "#858997", 6.5)
    f("M42 61 Q54 33 96 22 L70 37 L68 52Z", "#555562")
    f("M92 22 Q133 15 154 43 L124 36 L144 44 L109 34Z", "#e4dfd2")
    fork(a, 53, 13, -22, 1)
    fork(a, 151, 10, 20, .94)
    fork(a, 107, 6, -8, 1.12)
    f("M52 39 L86 34 L95 41 L111 33 L130 36 L155 25 L158 52 L60 66Z", "#cc7825", 5)
    f("M58 42 L85 37 L95 44 L112 38 L118 40 L96 51 L80 46 L65 55Z M124 40 L152 29 L149 43Z", "#ffdc60")
    f("M39 66 Q62 54 107 49 L136 46 L145 49 L158 45 L172 48 L181 66 L166 72 Q100 67 44 89Z", "#a6aab5", 6)
    f("M42 69 L68 60 L83 74 L45 84Z M143 52 L159 49 L169 51 L176 64 L165 65Z", "#616474")
    f("M77 60 L101 53 L132 50 L143 52 L128 58 L144 58 L156 66 L103 65 L111 61 L84 68Z", "#e1e4df")
    f("M116 54 L134 51 L126 56 L136 59 L105 61Z M154 51 L160 49 L168 52 L173 59Z", PAPER)
    l("M68 62 L81 76 M135 48 L145 54 L154 52", 3.7)
    f("M83 72 L93 62 L89 70 L99 65 L94 71Z M123 65 L130 59 L127 65Z", "#686575")
    stud(a, 57, 71)
    stud(a, 162, 58, 4)
    # A hex bolt through the weld.
    f("M99 37 L105 29 L119 28 L127 37 L122 49 L108 52 L99 45Z", "#54515c", 4)
    f("M104 36 L108 30 L118 29 L123 36 L120 41 L109 43Z", "#d7d8cf")
    l("M109 38 L117 33", 3.5)


def king_ear(a, far):
    turn = {"calm": 0, "angry": -27, "uneasy": -35, "glad": 9}[a.m]
    a.group(f"translate(157 77) scale(-.71 .88) rotate({turn})" if far else
            f"translate(53 80) rotate({turn})")
    f = a.path
    f("M-15 7 Q-42 -9 -34 -47 Q-16 -52 8 -27 L11 -5Z", "#eee0bd", 6.6)
    f("M-31 -40 Q-33 -10 -9 1 L5 -22 L-14 -18Z", "#ad9883")
    f("M-24 -35 Q-8 -34 4 -15 L-10 -19 L-8 -7 Q-25 -12 -24 -35Z")
    f("M-29 -43 Q-16 -43 0 -28 L-17 -36Z", PAPER)
    a.end()


def royal_mask(a):
    f = a.path
    face = ("M34 68 L154 46 L173 76 L174 91 L187 104 L179 106 L194 120 L181 124 "
            "L186 134 L171 141 L166 159 L149 177 L127 186 L104 181 L88 184 L63 165 "
            "L37 153 L46 149 L16 132 L29 127 L12 114 L30 104 L24 94 L38 94Z")
    f(face, "#938474")
    a.clip("ruff", face)
    f("M18 60 L84 66 L62 111 L30 142 L-1 111Z M28 132 L128 138 L176 120 L180 188 L73 190Z", "#504347")
    f("M20 109 L43 110 L31 98 L65 106 L95 132 L82 140 L130 177 L160 175 L130 190 L50 172 L3 138Z", "#c2ab91")
    f("M9 115 L50 128 L43 119 L95 143 L82 153 L99 171 L72 155 L77 165 L29 143Z M160 108 L179 104 L178 114 L196 112 L185 145 L158 144Z", "#f1e2c4")
    f("M27 127 L61 142 L50 131 L73 144 L66 144 L77 154Z M163 123 L187 118 L178 127 L183 130 L165 135Z", PAPER)
    # One continuous band of black from cheek to cheek.
    f("M27 84 L100 60 L168 59 L187 99 L169 99 L178 110 L160 131 L138 136 L114 124 L77 141 L45 121 L54 119 L24 104 L45 105Z", "#261f29")
    f("M29 89 L77 90 L116 111 L131 106 L171 76 L172 100 L155 121 L120 116 L84 134 L61 118 L70 120 L41 101 L52 102Z")
    f("M41 95 L63 101 L50 102 L64 116 L33 101 L49 105Z M157 114 L171 91 L172 105Z", "#47404b")
    a.end()
    a.line(face, 6.8)


def royal_eyes(a):
    m, f = a.m, a.path
    lid = "swagger" if m == "calm" else m
    px, py, r = {"calm": (26, 0, 13), "angry": (29, 1, 9),
                 "uneasy": (18, -2, 9), "glad": (22, -5, 11)}[m]
    brow = {
        "calm": "M-14 -12 L-4 -25 L5 -21 L4 -27 L33 -20 L42 -24 L48 -8 L34 -9 L3 -17Z",
        "angry": "M-13 -19 L-8 -30 L10 -26 L6 -31 L37 -11 L46 -15 L48 0 L34 -3 L1 -21Z",
        "uneasy": "M-10 -5 L-1 -18 L16 -22 L12 -25 L29 -24 L39 -33 L44 -20 L34 -17 L15 -16Z",
        "glad": "M-10 -9 L-4 -23 L3 -22 L15 -29 L13 -32 L38 -29 L45 -16 L23 -20 L9 -18Z",
    }[m]
    for far, x, y, sx in ((False, 63, 104, 1.07), (True, 168, 100, -.79)):
        eye(a, x, y, sx, 1, lid, "glow",
            (44-px if far else px, py, r), "#ffc10e")
        a.group(f"translate({x} {y}) scale({sx} 1)")
        f(brow, "#fff1cf", 3.8)
        if m == "calm":
            f("M-1 -17 L10 -21 L25 -16 L17 -16Z", "#967d6f")
        elif m == "glad":
            f("M-4 6 L6 12 L31 6 L12 17Z", "#75625c")
        elif m == "uneasy":
            f("M2 12 L13 19 L29 19 L17 22Z", "#967d6f")
        a.end()


def royal_muzzle(a):
    m, f, l = a.m, a.path, a.line
    f("M71 135 L96 122 L112 105 L125 104 L140 112 L162 119 Q180 132 165 148 L152 153 L148 169 L133 178 L110 174 L92 162 L81 145 L67 140Z", "#f1e3c8", 4.5)
    f("M69 138 L103 124 L89 137 L102 136 L95 145 L115 161 L144 165 L142 171 L130 176 L109 170 L87 152Z", "#b49a80")
    f("M107 127 L119 111 L147 117 L162 123 L156 141 L133 143 L115 135 L98 135Z M117 169 L144 164 L133 172Z", PAPER)
    if m == "calm":
        f("M82 136 Q110 152 155 143 Q146 164 119 163 Q99 161 82 136Z", MOUTH, 4.8)
        f("M91 142 Q115 152 150 146 L144 152 L112 155 L106 159 L103 152Z", PAPER)
        f("M114 166 L137 163 L130 169Z", "#aa886e")
        f("M77 143 L78 133 L92 133 L83 137Z M152 140 L160 140 L159 147Z")
    elif m == "uneasy":
        f("M101 159 Q106 145 124 145 L145 145 L154 158 L129 154 L117 159Z", MOUTH, 4.7)
        f("M108 153 L119 147 L143 147 L147 151 L123 150 L117 155Z", PAPER)
        f("M112 164 L142 161 L128 168Z", "#947967")
    elif m == "angry":
        f("M87 154 L96 142 L109 135 L148 139 Q158 143 158 162 L151 178 Q121 172 106 177 L93 172Z", MOUTH, 5)
        f("M91 153 L99 145 L149 148 L155 165 L146 161 L136 165 L110 161 L95 169Z")
        f("M99 145 L111 138 L148 142 L154 148 L149 157 L143 147 L116 146 L109 156 L104 146Z", PAPER)
        f("M104 171 Q117 155 131 162 Q143 158 148 174 L128 171Z", "#ec6256")
        f("M97 170 L101 159 L110 170 L136 169 L147 164 L150 174 L121 172 L106 175Z", PAPER)
        l("M86 148 L91 137 L101 133", 4)
    else:
        f("M80 130 Q105 147 159 141 Q151 176 125 177 Q100 177 80 130Z", MOUTH, 5)
        f("M88 137 Q114 148 154 144 L146 153 L141 151 L113 153 L108 159 L102 149Z", PAPER)
        f("M108 168 Q117 158 129 163 Q142 158 146 166 Q132 181 108 168Z", "#ed6860")
        f("M112 167 L122 165 L132 166 L122 169Z", "#ffad80")
        l("M76 136 L78 129 L87 128", 4)
    f("M122 125 Q123 116 145 115 Q162 114 159 125 L148 137 Q140 141 133 135Z", INK, 3)
    f("M128 124 L135 119 L152 118 L156 122 L145 127Z", "#55505a")
    f("M138 120 L152 119 L147 122 L135 123Z", "#c4c8ce")


def king_ringtail(a):
    exhaust(a)
    plate(a)
    pose(a)
    a.group("translate(10 8) scale(.935 .95)")
    king_ear(a, True)
    royal_mask(a)
    king_ear(a, False)
    crown(a)
    royal_eyes(a)
    royal_muzzle(a)
    a.end()
    a.end()


def plumage(a):
    f = a.path
    head = ("M49 153 L21 153 L33 139 L6 143 L22 123 L9 122 L26 95 L12 101 L23 70 "
            "L11 75 Q16 49 51 30 Q25 32 12 40 Q20 16 68 15 L54 7 Q88 3 108 23 "
            "Q164 30 165 94 L147 117 L134 157 L153 177 L84 194 L61 172Z")
    f(head, "#343356")
    a.clip("crest", head)
    f("M3 49 Q31 6 85 23 L51 24 L72 30 L23 67 L38 46 L-2 74Z M4 111 L33 69 L79 37 L44 74 L63 66 L30 113 L33 92Z", "#32677c")
    f("M12 39 Q37 13 76 20 L43 24 L53 27Z M18 62 Q43 35 62 33 L33 52 L36 45Z", "#53b1b2")
    f("M7 155 L40 92 L36 110 L58 81 L73 54 L151 39 L113 71 L93 116 L113 147 L62 164 L23 172Z", "#211e34")
    f("M49 149 L68 114 L79 99 L82 111 L112 123 L137 100 L145 165 L92 183 L70 159 L73 141Z", "#553882")
    f("M78 121 L87 134 L120 116 L144 118 L130 159 L119 154 L99 169 L104 142 L84 155Z", "#9259da")
    f("M68 86 L76 65 L113 42 L146 42 L162 63 L166 91 L140 100 L120 80 L103 74Z", "#7051ac")
    f("M113 64 L134 56 L152 58 L159 68 L148 65 L138 71Z M113 142 L135 131 L122 149 L124 141Z", "#ac8be4")
    f("M18 143 L44 108 L65 98 L39 133 L43 121Z M54 131 L76 108 L62 142Z", "#563d86")
    a.end()
    a.line(head, 6.6)
    # A fan of coverts where the ear would be.
    turn = {"calm": 1, "uneasy": -24, "glad": 14}[a.m]
    a.group(f"rotate({turn} 67 89)")
    f("M72 75 L45 72 L23 68 L36 82 L8 88 L25 99 L14 108 L42 111 L58 106 L72 97", "#26253e", 5)
    f("M20 90 L40 85 L66 85 L39 98 L44 93 L30 95Z M33 105 L53 95 L70 93 L52 103Z", "#565290")
    f("M31 90 L49 86 L38 91Z M38 102 L54 96 L45 101Z", "#748fbb")
    a.end()


def goggles(a):
    f, l = a.path, a.line
    f("M23 68 Q42 33 105 26 L102 54 Q57 56 34 87 L20 85Z", "#814527", 6)
    f("M26 68 Q52 39 84 37 L66 45 L70 46 L28 75Z", "#c07b37")
    f("M49 47 L59 41 L70 60 L58 66Z", "#e6a141", 4)
    f("M53 48 L59 44 L64 53Z", PAPER)
    f("M100 16 Q134 1 156 19 L161 40 L143 45 L114 42Z", "#e7ac47", 5.5)
    f("M117 27 L141 21 L138 32 L119 37Z")
    for transform in ("translate(148 30) rotate(-18) scale(.76 .93)",
                      "translate(95 36) rotate(-15)"):
        a.group(transform)
        f("M-8 -28 Q11 -29 20 -18 L22 17 Q14 26 -6 28 Q-34 27 -34 1 Q-34 -24 -8 -28Z", "#884325", 5.8)
        f("M-27 -14 Q-22 -22 -5 -23 L-16 -9 L-30 -4Z M-30 5 L-12 10 L-10 19 L-24 17Z", "#d59133")
        a.oval(2, 0, 26, 27, "#e5a035", 5.2)
        f("M-20 -11 Q-10 -31 15 -21 L11 -13Z M12 13 L25 1 L21 13 L9 23Z", "#fff090")
        a.oval(2, 0, 18, 18, "#53d9ef", 4.4)
        f("M-14 -3 Q-12 -14 3 -16 L10 -13 L-11 8Z M-4 15 L17 -5 Q18 10 8 14Z", "#25829f")
        f("M-10 -6 Q-4 -16 6 -12 L-10 1Z M1 7 L13 -5 L14 -1Z", "#f1ffff")
        a.end()
    l("M124 33 L128 32", 4)


def raven_gaze(a):
    f, m = a.path, a.m
    f("M53 93 L67 77 L76 78 Q103 66 129 87 L139 82 L151 70 L164 69 L165 93 L143 110 L110 120 L86 113 L69 99 L72 95Z")
    lid = {"calm": "quick", "uneasy": "uneasy", "glad": "glee"}[m]
    px, py, r = {"calm": (28, 0, 10), "uneasy": (18, -1, 7.8), "glad": (25, -6, 7.4)}[m]
    for far, x, y, sx, sy in ((True, 166, 81, -.65, .85), (False, 70, 93, 1.27, 1.18)):
        a.group(f"translate({x} {y}) scale({sx} {sy})")
        if m == "uneasy":
            f("M-5 -8 L4 -20 L22 -23 L37 -32 L44 -23 L34 -18 L11 -14Z", "#a188d8", 4)
        elif m == "glad":
            f("M-4 -6 Q5 -37 34 -24 L43 -14 L20 -19 L8 -14Z", "#9974d7", 4)
        else:
            f("M-9 -9 L-2 -21 L2 -18 L16 -25 L42 -14 L44 -4 L14 -15Z", "#9a79ce", 4)
        a.end()
        eye(a, x, y, sx, sy, lid, "#9b4718",
            (42-px if far else px, py, r), "#ffdc47")
    f("M63 94 L78 107 L68 105 L63 113 L60 103 L48 106Z")
    f("M54 111 L70 107 L64 113 L76 109 L86 116 L63 118 L68 114Z", "#9f76d9")
    if m == "uneasy":
        f("M52 96 Q62 109 57 115 Q51 119 47 113 Q45 110 52 96Z", "#67cfeb", 3.2)
        f("M53 101 L56 109 L53 112Z", PAPER)


def beak(a):
    f, l, m = a.path, a.line, a.m
    if m == "glad":
        f("M84 111 L170 115 L160 145 L149 164 L133 157 Q104 145 84 111Z", MOUTH, 5)
        f("M93 116 L140 117 L161 133 L132 128 L120 140Z")
        f("M103 132 Q118 121 131 132 Q145 130 152 151 L133 147Z", "#eb5c59", 3)
        f("M118 133 L127 132 L135 141Z", "#ffb477")
        f("M91 121 L121 142 L146 149 L161 142 L153 165 Q123 166 91 121Z", "#302d45", 4.5)
        f("M125 148 L150 154 L156 148 L152 158Z", "#71668b")
    elif m == "uneasy":
        f("M96 128 Q107 105 135 109 L173 126 L151 147 L120 126Z", MOUTH, 5)
        f("M111 120 L131 122 L158 128 L148 135 L126 125Z", "#f16e59")
        f("M93 130 Q106 119 121 126 L152 140 L176 127 Q158 161 127 143 L111 132Z", "#2e2d46", 4.4)
        f("M124 131 L151 142 L140 144Z", "#7d739e")
    else:
        f("M86 112 L171 119 L155 143 L128 144 L110 134Z", "#29263c", 5)
        f("M100 120 L164 124 L153 135 L142 132 L121 133Z", "#dc613e")
        f("M124 136 L154 137 L148 141 L130 140Z", "#656287")
    hinge = {
        "calm": "L146 123 Q113 127 86 111",
        "uneasy": "L146 123 Q116 112 94 129",
        "glad": "L146 120 Q108 120 86 109",
    }[m]
    upper = ("M120 105 L133 85 Q138 80 149 86 Q182 101 193 135 "
             "L179 130 " + hinge + " L107 109Z")
    f(upper, "#393756", 5.6)
    f("M117 109 L135 88 L142 87 L160 96 L180 115 L151 103 L134 100Z", "#73769c")
    f("M139 88 Q160 92 181 117 L160 102 L166 109Z", "#d4e6ed")
    f("M110 116 L123 113 L141 117 L135 109 L178 123 L189 131 L146 121 L126 121Z")
    f("M135 100 Q138 95 146 101 L144 104 L134 105Z")
    if m == "uneasy":
        l("M91 121 L92 132", 4)
    else:
        f("M83 119 L81 108 L97 107 L88 113Z")


def neckerchief(a):
    f, l = a.path, a.line
    f("M-9 166 Q14 123 60 143 L105 179 L83 211 L-8 207Z", PAPER, 6.5)
    f("M-4 176 L20 161 L15 171 L45 159 L37 167 L65 158 L75 184 L50 210 H-6Z", "#c3c2d2")
    f("M-6 195 L18 181 L12 190 L42 181 L20 205 H-6Z", "#686582")
    f("M34 172 L44 138 Q79 162 133 158 L153 170 L161 204 L78 210 L59 189 L33 210 L6 205Z", "#d73432", 6.5)
    f("M45 157 L71 179 L101 188 L73 188 L100 206 L77 208 L58 184 L19 207 L37 185 L49 177Z M105 192 L136 182 L150 194 L145 207 L111 207 L131 192Z", "#7d2030")
    f("M51 146 L88 158 L133 162 L145 170 L126 167 L106 173 L116 168 L77 165 L55 156Z M68 171 L91 178 L110 177 L98 184Z", "#ff7251")
    l("M45 160 L60 182 L37 177", 4)
    # The cord passes behind the throat feathers.
    cord = "M54 141 Q85 167 138 178 L133 148"
    l(cord, 6)
    l(cord, 2, "#efa654")
    a.oval(136, 160, 5, 6, "#a9793e", 3.6)
    a.oval(137, 158, 2.2, 2.3, "#ffe588")
    a.group("translate(142 178) rotate(13)")
    f("M-23 -13 H23 V12 H-23Z", "#f7bd58", 4)
    l("M-23 -5 H23 M-23 4 H23", 3.5)
    f("M-17 -18 H17 V18 H-17Z", "#16505c", 5)
    f("M-11 -12 H11 V12 H-11Z", "#39f6ee")
    f("M-7 -8 H5 L-2 3 H-7Z", "#e6ffff")
    a.end()


def jinx(a):
    pose(a, -2)
    a.group("translate(1 5) scale(.98 .98)")
    plumage(a)
    goggles(a)
    raven_gaze(a)
    beak(a)
    a.end()
    a.end()
    neckerchief(a)


def cable(a, curve, blue=False):
    dark, mid, light = (("#143a84", "#008dea", "#70ecff") if blue else
                        ("#a33714", "#ff7913", "#ffcb45"))
    a.line(curve, 21)
    a.line(curve, 13, dark)
    a.group("translate(1 -2)")
    a.line(curve, 10, mid)
    a.line(curve, 2.6, light)
    a.end()


def connector(a, x, y, turn):
    a.group(f"translate({x} {y}) rotate({turn})")
    a.path("M-8 -11 H8 L10 0 L7 11 H-8 L-10 1Z", "#666578", 4.6)
    a.path("M-6 -8 H6 L7 3 H-7Z", "#c4c3c2")
    a.path("M-6 -7 H5 L6 -3 H-2Z", PAPER)
    a.end()


def live_wires(a):
    f = a.path
    f("M-6 203 V153 L18 122 L152 138 L176 186 L202 208Z", "#403442", 6.5)
    cable(a, "M138 149 Q211 155 145 207", True)
    cable(a, "M63 149 Q129 181 169 211")
    cable(a, "M61 166 Q18 161 19 98", True)
    connector(a, 19, 100, 83)
    cable(a, "M167 154 Q121 210 8 174")
    connector(a, 42, 182, 12)
    cable(a, "M149 144 Q122 206 61 206", True)
    cable(a, "M29 129 Q51 190 119 177", True)
    cable(a, "M35 145 Q71 209 154 186 Q183 176 169 153")
    connector(a, 116, 189, -1)
    cable(a, "M-14 170 Q42 149 68 217", True)
    connector(a, 23, 172, 24)


def sparks(a):
    f = a.path
    for turn in ("translate(19 87) rotate(-8) scale(.93)", "translate(173 167) rotate(46) scale(.79)"):
        a.group(turn)
        f("M-5 -1 L-14 -16 L-7 -13 L-9 -35 L0 -24 L8 -41 L7 -14 L16 -15 L5 0Z", "#ff7515", 4)
        f("M-2 -2 L-10 -13 L-4 -10 L-5 -23 L1 -17 L5 -28 L3 -9 L10 -11 L3 -2Z", "#ffff95")
        f("M0 -2 L-3 -13 L1 -10 L3 -15 L2 -3Z", PAPER)
        a.end()


def pointed_ear(a, far):
    turn = {"calm": -3, "uneasy": -38, "glad": 12, "angry": -22}[a.m]
    a.group(f"translate(140 70) scale(-.81 .93) rotate({turn-8})" if far else
            f"translate(66 77) rotate({turn})")
    f = a.path
    f("M-19 8 Q-49 -12 -44 -52 Q-23 -57 13 -22 L10 -8Z", "#b49a79", 6.6)
    f("M-29 -5 Q-43 -25 -39 -47 Q-18 -45 6 -24 L-21 -12Z", "#ffe9ba")
    f("M-24 -8 Q-34 -21 -32 -38 Q-11 -33 1 -13 L-15 -19 L-11 -6Z")
    f("M-29 -35 L-20 -30 L-25 -29 L-24 -16Z", "#754840")
    f("M-30 0 L-20 -13 L-23 -22 L-8 -15 L-12 -22 L4 -19 L4 -2Z", "#9f856b")
    f("M-26 -3 L-19 -13 L-8 -8 L-10 -15 L3 -9Z", "#f8dba6")
    a.end()


def hackles(a):
    f = a.path
    shape = ("M44 76 L23 53 L49 58 L32 38 L61 45 L49 16 L78 34 L71 6 L98 31 "
             "L108 9 L118 35 L132 21 L131 47 L148 36 L147 61 L165 71 L171 88 "
             "L184 84 L181 97 L194 104 L181 117 L186 123 L166 138 L147 163 L116 172 "
             "L90 165 L76 166 L78 158 L48 151 L57 146 L23 138 L36 129 L14 119 L33 106 "
             "L23 95 L36 91 L24 80Z")
    f(shape, "#8c7561")
    a.clip("hackles", shape)
    f("M26 74 L60 74 L47 51 L82 66 L73 41 L103 66 L107 46 L124 66 L151 46 L158 72 L174 81 L187 119 L154 166 L130 191 L40 159 L14 120Z", "#4e4040")
    f("M23 43 L65 66 L52 43 L78 54 L65 29 L98 53 L92 29 L109 47 L109 24 L121 48 L134 34 L132 60 L157 46 L146 79 L132 86 L119 67 L96 75 L51 73Z", "#c4a581")
    f("M78 17 L100 39 L94 38 L102 52 L81 33Z M113 39 L119 45 L114 55Z M128 55 L148 39 L136 60Z", "#ffe1a7")
    f("M62 28 L75 39 L70 28 L90 56Z M103 62 L100 43 L116 63 L125 52 L122 79Z")
    f("M16 75 L61 60 L80 83 L67 126 L84 157 L29 135 L46 128 L10 114Z", "#c7ab85")
    f("M21 81 L63 78 L50 92 L31 91 L43 87Z M17 118 L59 101 L70 125 L54 118 L57 127Z M152 64 L178 81 L183 109 L154 114Z", "#ffe9bd")
    f("M15 124 L52 132 L40 126 L69 133 L61 129 L84 139 L80 145 L96 158 L77 157 L47 149Z M158 128 L189 105 L179 120 L183 123 L169 138Z", "#a28569")
    f("M37 97 L51 88 L43 82 L72 60 L95 73 L131 95 L158 71 L181 83 L173 91 L195 99 L172 109 L180 112 L148 132 L120 114 L83 144 L49 121 L59 119 L30 111 L48 105Z", "#2f252a")
    f("M45 105 L62 79 L103 78 L126 94 L133 93 L166 82 L182 98 L167 108 L169 111 L144 122 L125 108 L82 133Z")
    a.end()
    a.line(shape, 6.5)


def mismatched_eyes(a):
    m, f = a.m, a.path
    big, small, near_pupil, far_pupil = {
        "calm": ("wild", "pluck", (26, -1, 13), (18, 0, 7)),
        "uneasy": ("panic", "wild", (17, -3, 8), (26, -1, 7)),
        "glad": ("glee", "glad", (25, -6, 8), (17, -6, 6)),
        "angry": ("angry", "angry", (28, 0, 8), (19, 1, 7)),
    }[m]
    eye(a, 55, 98, 1.31, 1.22, big, "#713720", near_pupil)
    eye(a, 171, 94, -.8, 1, small, "#7c3d1b", far_pupil)
    for far in (False, True):
        a.group("translate(170 94) scale(-.76 .84)" if far else "translate(53 98) scale(1.28 1)")
        if m == "uneasy":
            brow = "M-10 -13 L-4 -26 L9 -29 L5 -35 L23 -34 L39 -46 L44 -34 L35 -29 L11 -24Z"
        elif m == "angry" or (far and m == "calm"):
            brow = "M-9 -17 L-4 -28 L5 -25 L1 -35 L21 -24 L23 -30 L42 -13 L45 -3 L12 -18Z"
        elif m == "glad":
            brow = "M-10 -8 L-4 -25 L7 -27 L6 -33 L21 -29 L24 -34 L43 -23 L46 -14 L18 -21Z"
        else:
            brow = "M-11 -9 L-9 -23 L-1 -23 L-4 -32 L11 -31 L10 -37 L29 -32 L31 -37 Q44 -33 48 -12 Q27 -37 -1 -16Z"
        f(brow, "#ffe5ad", 3.7)
        a.end()
    if m == "glad":
        f("M39 109 L63 112 Q85 102 111 101 L91 107 L103 109 L84 115 L87 120 L69 131Z M149 107 L178 99 L165 112Z", "#705850")
        f("M52 114 L72 115 L89 110 L75 119 L82 120 L70 124Z", "#c7a17e")
    elif m == "calm":
        f("M41 108 L52 111 L63 125 L51 119Z M76 131 L102 124 L88 132Z", "#9d7d68")


def rat_grin(a):
    f, m = a.path, a.m
    f("M71 135 L99 127 L95 122 L115 118 L127 101 L142 111 L158 112 Q178 118 169 136 L155 147 L147 161 L122 170 L100 161 L91 149 L76 146 L82 141Z", "#f7d9a5", 4.5)
    f("M77 135 L105 130 L97 137 L113 153 L137 160 L130 166 L107 161 L87 144Z", "#b29275")
    f("M115 124 L128 106 L136 116 L151 119 L154 131 L142 138 L125 128 L108 131Z M129 159 L151 149 L143 160Z", "#fff1c9")
    if m == "calm":
        f("M88 135 Q109 151 158 136 L148 151 L122 159 L108 156Z", MOUTH, 4.8)
        f("M96 142 L113 144 L121 151 L136 147 L130 152 L112 155Z", "#f5836c")
        f("M116 142 L141 140 L138 152 L130 154 L127 151 L125 155 L117 155Z", PAPER, 3.4)
        f("M84 141 L84 130 L97 132 L90 135Z")
    elif m == "uneasy":
        f("M106 158 Q115 140 126 140 Q144 138 152 153 L140 160 L123 156Z", MOUTH, 5)
        f("M123 142 L139 143 L137 150 L123 149Z", PAPER)
        f("M91 152 L102 144 L96 154Z")
    elif m == "glad":
        f("M83 129 Q110 150 159 136 Q141 181 110 164 Q95 156 83 129Z", MOUTH, 5)
        f("M106 158 Q118 147 127 157 L142 155 Q127 174 106 158Z", "#ef7067")
        f("M98 139 L145 140 L140 146 L133 146 L130 154 L117 152 L116 146 L104 145Z", PAPER, 3)
        f("M79 136 L78 125 L92 126 L84 130Z")
    else:
        f("M83 152 L91 140 L108 133 L125 136 L149 140 L155 154 L147 160 L121 149 L93 155Z", PAPER, 5)
        f("M90 151 L98 142 L118 141 L119 135 L123 145 L142 146 L143 139 L151 153 L119 147 L106 145Z")
        f("M81 144 L87 132 L101 129 L91 135Z")
    f("M137 122 Q140 111 158 111 Q172 112 168 122 Q164 133 149 133 Q136 132 137 122Z", INK, 3)
    f("M141 121 Q146 113 159 115 L165 119 L156 124Z", "#67565b")
    f("M147 118 Q153 114 161 117 L156 120Z", PAPER)
    f("M110 127 L112 123 L116 125Z M119 132 L122 128 L125 132Z")
    f("M81 130 L53 125 L77 127Z M78 137 L58 140 L75 134Z", "#ffdc9c")


def zip_face(a):
    live_wires(a)
    pose(a, 1)
    pointed_ear(a, True)
    hackles(a)
    pointed_ear(a, False)
    mismatched_eyes(a)
    rat_grin(a)
    a.end()
    sparks(a)


def battery(a):
    f, l = a.path, a.line
    # Barrel, steel hoops and insulated terminals.
    f("M-14 44 L89 32 Q129 28 138 101 L138 159 L-14 183Z", "#434e69", 7)
    f("M-5 61 L95 40 L78 63 L-5 87Z", "#78899d")
    f("M-5 96 L39 82 L77 145 L31 174 L-5 178Z", "#24273e")
    f("M15 41 L42 38 Q18 82 44 171 L14 176 Q-8 102 15 41Z", "#a8b8c3", 5.4)
    f("M16 45 L37 42 L29 56 L11 62Z M10 66 L30 60 L29 70 L8 81Z", PAPER)
    f("M7 93 L29 82 L31 135 L15 131 L26 145 L31 173 L15 175Z", "#53617f")
    f("M70 34 L102 31 L94 77 L56 98Z", "#b8c8ce", 5)
    f("M72 37 L96 35 L89 42 L66 46Z", PAPER)
    l("M13 111 L20 143", 4, "#a8b8c3")
    for x, y in ((23, 37), (93, 29)):
        a.group(f"translate({x} {y})")
        f("M-9 -17 L-5 -21 L7 -21 L10 -17 L10 6 H-9Z", "#7c889f", 5.6)
        f("M0 -17 H6 V3 L-1 -1Z", PAPER)
        f("M-14 -4 L13 -5 L14 6 L8 11 L-10 11 L-14 7Z", "#747e96", 4.4)
        f("M-7 -1 H10 V4 L0 7 H-6Z", "#dce5e6")
        a.end()
    arc = "M24 16 L43 6 L44 21 L60 10 L55 25 L79 14 L77 6 L91 8"
    l(arc, 7.2, "#178cff")
    l(arc, 3.5, "#95ffff")
    f("M41 4 L48 5 L46 13Z M75 18 L78 14 L85 23Z", "#efffff")


def mouse_ear(a, turn, fur, inner, fold):
    f = a.path
    a.group(f"rotate({turn})")
    f("M-14 17 Q-47 9 -49 -26 Q-52 -61 -20 -64 Q8 -69 20 -42 Q32 -19 16 2 L5 8Z", fur, 6.7)
    f("M-32 0 Q-54 -24 -37 -48 Q-24 -65 -4 -55 Q16 -46 13 -22 L5 -6 L-9 6Z", inner, 4)
    f("M-30 0 Q-54 -30 -30 -47 L-35 -31 L-28 -36 L-26 -22 L-10 -32 L3 -9 L-9 6Z", fold)
    f("M-28 -50 Q-10 -60 3 -42 L-13 -48 L-8 -43Z", "#ffc09a")
    f("M-35 -3 L-30 -10 L-22 -6 L-23 -14 L-12 -10 L-14 -21 L0 -14 L6 -17 L13 -5 L7 15 L-18 11Z", fur)
    f("M-29 -3 L-19 -3 L-21 -9 L-8 -5 L-10 -16 L4 -10 L-4 -4 L5 -1 L-19 8Z", "#93838a")
    f("M-15 0 L-3 -3 L-8 2 L5 0 L-7 7Z", "#f3e9d7")
    a.end()


def field_mouse(a):
    f = a.path
    shape = ("M56 99 Q64 48 112 42 L99 33 Q122 32 137 47 L147 43 L153 57 Q179 62 176 98 "
             "L189 120 L175 141 L161 149 L148 164 L129 173 L99 171 L86 165 L75 168 "
             "L71 159 L51 157 L56 151 L29 146 L46 133 L31 126 L51 111 L42 106Z")
    f(shape, "#d5d6d0")
    a.clip("silver", shape)
    f("M24 47 L142 31 L122 53 L134 49 L114 68 L99 66 L106 71 L92 78 L82 100 L105 122 L95 137 L150 170 L82 181 L13 150Z", "#8d94a4")
    f("M39 93 L81 55 L117 35 L100 54 L108 55 L88 66 L87 79 L78 88 L70 114 L44 131 L59 136 L46 146 L72 144 L66 151 L112 171 L87 183 L29 158Z", "#555a70")
    f("M63 81 L86 46 L99 39 L93 50 L112 44 L86 67 L93 64 L78 87Z M125 37 L151 51 L130 55 L140 48Z", "#29283a")
    f("M112 66 L134 42 L127 56 L142 53 L133 64 L149 59 L140 83 L154 95 L172 103 L178 125 L137 123 L118 114 L131 100Z", PAPER)
    f("M139 72 L165 56 L177 74 L156 68 L147 80Z M96 109 L126 110 L112 121Z", "#9391a1")
    f("M36 130 L79 114 L72 124 L120 114 L134 103 L152 104 L185 124 L151 157 L117 164 L88 149 L96 148 L65 138 L77 134Z", "#f1eddb")
    f("M73 130 L113 116 L130 118 L109 125 L119 129 L90 132Z M158 135 L174 131 L164 144 L148 155 L142 155Z", PAPER)
    f("M61 142 L93 144 L87 139 L122 147 L108 152 L128 165 L150 159 L136 171 L98 165Z", "#b7b6ba")
    a.end()
    a.line(shape, 6.6)


def bold_eyes(a):
    f, m = a.path, a.m
    for far, x, y, sx in ((False, 82, 99, 1.02), (True, 174, 92, -.67)):
        a.group(f"translate({x} {y}) scale({sx} 1)")
        f("M-8 -13 L6 -19 L28 -15 L47 0 L39 16 L17 19 L-2 8Z", "#838090")
        if m == "glad":
            f("M-6 -6 L-1 -19 Q16 -34 39 -22 L44 -12 Q18 -28 -6 -6Z")
        else:
            f("M-9 -10 L-3 -22 L8 -25 L5 -21 L31 -15 L43 -17 L45 -8 L34 -7 L6 -16Z")
        if m == "glad":
            f("M-6 -2 L14 -4 L9 5Z M2 7 Q18 11 43 -2 L28 10 L15 12Z")
        else:
            f("M-5 -7 L12 -4 L3 7Z M6 10 Q23 19 38 10 L29 16 L19 17Z")
        a.end()
        pupil = (18 if far else 26, -1, 10.6) if m == "calm" else (20 if far else 24, -4, 8.5)
        eye(a, x, y, sx, 1.06,
            "pluck" if m == "calm" else "glad", "#364974", pupil)


def whiskers(a, strokes, color):
    # Let the two arcs meet in a point beyond the cheek.
    for x, y, cx, cy, tx, ty in strokes:
        d = f"M{x} {y-2} Q{cx} {cy-3} {tx} {ty} Q{cx} {cy+1} {x} {y+2}Z"
        a.path(d, color, 1.8)


def brave_grin(a):
    f = a.path
    if a.m == "calm":
        f("M90 128 Q125 143 166 125 Q157 150 132 157 Q112 157 90 128Z", MOUTH, 4.8)
        f("M99 134 Q132 143 160 130 L151 139 L143 141 L141 149 L136 149 L134 145 L133 149 L129 149 L126 143 L110 143Z", PAPER)
        f("M114 148 L130 151 L141 150 L128 155Z", "#f17364")
    else:
        f("M86 123 Q119 140 165 124 Q164 152 143 166 Q112 174 86 123Z", MOUTH, 5)
        f("M95 129 Q132 141 160 129 L153 137 L147 138 L144 149 L139 149 L137 144 L136 149 L130 149 L126 141 L107 140Z", PAPER)
        f("M111 154 Q123 146 138 155 L153 152 Q136 178 111 154Z", "#f5786e")
        f("M119 154 L130 153 L138 158Z", "#ffb882")
    f("M85 134 L86 124 L99 124 L90 129Z M164 121 L171 121 L169 131Z")
    f("M125 114 L139 95 L153 104 L173 103 L185 115 L157 130 L134 119Z", PAPER)
    f("M144 113 Q150 103 174 105 Q184 108 180 117 L169 128 L160 129 L147 122Z", INK, 2.8)
    f("M150 114 L160 108 L175 109 L170 116 L159 118Z", "#51536b")
    f("M157 112 L167 109 L174 110 L166 113Z", "#eaffff")
    f("M113 161 L127 164 L139 161 L129 168Z" if a.m == "calm" else
      "M79 117 L89 119 L83 122 L72 125Z", "#938c94")
    f("M116 117 L119 113 L122 117Z M127 121 L130 117 L133 121Z M107 123 L110 120 L112 124Z")
    whiskers(a, ((105, 119, 65, 106, 20, 112), (92, 124, 49, 122, 12, 142),
                 (86, 134, 57, 142, 33, 168), (178, 106, 190, 97, 202, 95),
                 (182, 119, 193, 117, 205, 122)), "#292634")


def flicker(a):
    f = a.path
    battery(a)
    f("M-6 209 L2 182 L47 156 L123 153 L186 193 L190 211Z", "#9196a4", 6.7)
    f("M76 167 L131 162 L162 203 L71 214 L61 181Z", "#dadbd4")
    f("M94 175 L145 171 L131 193 L119 187 L106 205Z M144 173 L167 186 L172 197Z", PAPER)
    f("M43 152 L76 152 L97 211 L63 208Z M146 162 L157 167 L186 210 L163 211Z", "#333248", 6)
    f("M55 165 L72 170 L82 195 L66 190Z M154 171 L161 177 L175 199Z", "#5b79a1")
    stud(a, 71, 184)
    pose(a, -2)
    glad = a.m == "glad"
    a.group("translate(151 82) scale(-.74 .94)")
    mouse_ear(a, 9 if glad else -7, "#deded7", "#ff9085", "#ac4751")
    a.end()
    field_mouse(a)
    a.group("translate(63 106)")
    mouse_ear(a, -4 if glad else 10, "#c4c4c3", "#ff8a83", "#b04452")
    a.end()
    bold_eyes(a)
    brave_grin(a)
    a.end()


def greatcoat(a):
    f, l = a.path, a.line
    f("M-8 212 L-2 175 L55 149 L147 146 L202 174 L210 211Z", "#636638", 7)
    f("M-4 184 L28 167 L39 195 L79 210 L43 208 L19 185 L-6 204Z M157 158 L204 183 L192 186 L167 178 L180 199 L150 212Z", "#343722")
    f("M-4 178 L30 160 L43 172 L0 193Z M148 166 L176 162 L207 177 L205 189Z", "#92944e", 5)
    f("M1 178 L27 166 L33 171Z M172 166 L203 178 L180 173Z", "#dfce75")
    stud(a, 21, 175)
    f("M30 165 L32 131 L158 123 L178 153 L158 204 L102 212Z", "#323527", 6)
    f("M42 147 L159 141 L131 214 L88 213Z", "#937f6c", 5)
    f("M65 168 L95 177 L128 177 L103 201 L102 191 L92 196Z")
    f("M24 169 L19 125 L55 141 L100 198 L96 211 L51 193Z M122 211 L144 166 L174 141 L167 179 L141 211Z", "#7b803d", 6)
    f("M27 148 L63 171 L79 192 L34 171Z M138 193 L146 172 L164 159 L155 183 L155 173Z", "#acad59")
    f("M29 135 L55 147 L85 186 L55 160 L59 167 L42 157Z M129 207 L154 186 L145 207Z", "#474925")
    l("M33 178 L40 209 M168 189 L163 206", 4)
    f("M44 165 L62 176 L64 187 L46 176Z", "#dda740", 3.6)
    f("M47 168 L58 176 L48 173Z", PAPER)


def thimble_cap(a):
    f = a.path
    dome = "M32 85 L46 23 Q50 5 105 6 Q155 5 158 21 L178 72Z"
    f(dome, "#a39f91", 6.7)
    f("M36 74 L49 25 Q51 14 79 11 L69 21 L62 54 L65 73Z", "#555462")
    f("M85 13 Q117 5 150 17 L135 20 L140 40 L131 36 L137 63 L92 65 L100 45 L92 51Z", "#ddd7be")
    f("M137 18 L154 22 L166 56 L151 50Z", "#777480")
    f("M106 11 L124 11 L132 25 L119 37 L120 27 L109 45Z", PAPER)
    # The pits turn into slots around the sides of the cap.
    for y, row in ((20, (61, 80, 102, 125, 146)),
                   (35, (54, 69, 91, 114, 137, 154)),
                   (51, (47, 61, 79, 102, 126, 147, 161))):
        for x in row:
            skew = (x-102)/58
            a.group(f"translate({x} {y+6*skew**2:.1f}) rotate({-14*skew:.1f}) scale({1-.49*abs(skew):.2f} 1)")
            a.oval(0, 0, 7, 6, "#34313c")
            a.oval(1, 1, 4.6, 4.4, "#6b6760")
            f("M-5 4 Q-2 8 6 3 Q2 12 -5 4Z", "#fff2c9")
            a.end()
    f("M32 68 Q105 48 175 60 L184 75 L181 83 Q122 67 39 94 L29 85Z", "#908d89", 6.2)
    f("M33 71 L69 62 L55 69 L82 71 L43 76 L37 85 L32 81Z M149 60 L172 63 L180 76 L155 71Z", "#565462")
    f("M71 65 Q119 54 164 62 L134 63 L149 68 L102 67 L115 64 L86 70Z", "#ede2bc")
    f("M108 61 L131 60 L127 65 L105 65Z M158 65 L171 64 L176 70Z", PAPER)
    a.line("M72 74 Q110 64 170 71", 3, "#544e52")


def marshal_fur(a):
    f = a.path
    face = ("M44 69 L158 62 L173 81 L177 103 L184 112 L180 115 L188 127 L178 130 "
            "L182 138 L168 142 L163 157 L146 166 L137 178 L128 175 L115 183 L108 178 "
            "L89 181 L95 174 L71 172 L75 167 L49 160 L55 152 L26 145 L39 136 "
            "L23 130 L35 119 L29 110 L39 101Z")
    f(face, "#b9a58a")
    a.clip("beard", face)
    f("M22 86 L79 75 L68 103 L84 116 L67 119 L78 137 L97 153 L143 168 L121 192 L35 160Z", "#7a695e")
    f("M29 101 L44 67 L174 55 L175 100 L153 90 L127 95 L116 89 L85 113 L68 106 L80 119 L53 112 L65 106Z", "#6e5b54")
    f("M22 109 L50 101 L46 110 L60 114 L41 115 L52 122 L32 123Z M32 135 L70 127 L66 134 L95 153 L59 139 L67 145Z", "#ccb99c")
    f("M49 153 L82 157 L70 147 L106 159 L160 146 L141 170 L131 177 L124 169 L106 177 L109 167 L82 171Z", "#4f4141")
    f("M58 132 L97 120 L92 115 L112 106 L116 98 L132 96 L141 111 L170 108 L161 116 L183 118 L164 126 L174 131 L155 140 L157 153 L141 152 L145 162 L130 161 L121 171 L117 166 L98 171 L101 162 L78 156 L88 150 L62 146 L77 142Z", "#efe0bf")
    f("M84 130 L111 119 L105 125 L124 122 L109 134Z M115 153 L147 151 L135 158 L123 160Z M132 109 L144 112 L160 119 L130 126Z", PAPER)
    f("M161 85 L176 87 L169 99 L146 107 L127 110 L141 101Z M161 111 L176 98 L181 111 L172 110 L179 115Z", "#ffedc8")
    f("M88 150 L99 141 L111 148 L103 148 L115 155 L144 152 L125 163 L105 158Z M97 121 L110 107 L102 118Z", "#ad957f")
    a.end()
    a.line(face, 6.7)


def marshal_eyes(a):
    f, angry = a.path, a.m == "angry"
    for far, x, y, sx in ((False, 63, 105, 1.09), (True, 170, 100, -.76)):
        a.group(f"translate({x} {y}) scale({sx} 1)")
        f("M-7 -16 L34 -12 L49 3 L36 14 L16 15 L1 8Z", "#4f413f")
        f("M-12 4 L1 0 L-4 5Z M-8 10 L4 6 L-2 11Z M4 9 Q25 20 42 6 L32 16 L17 18Z")
        a.end()
        pupil = (17 if far else 26, 1, 7) if angry else (20 if far else 24, -1, 8.3)
        eye(a, x, y, sx, 1, "angry" if angry else "strict",
            "#695139", pupil)
        a.group(f"translate({x} {y}) scale({sx} 1)")
        brow = ("M-11 -20 L-2 -30 L4 -26 L7 -33 L31 -16 L40 -16 L49 -6 L44 2 L30 -2 L4 -17Z"
                if angry else "M-13 -7 L-7 -19 L1 -16 L-1 -24 L10 -21 L10 -25 L35 -13 L43 -15 L48 -6 L41 0 L27 -4 L4 -10Z")
        f(brow, "#d7c4a5", 4.4)
        f("M-4 -21 L17 -16 L36 -7 L27 -7Z" if angry else
          "M-6 -12 L1 -14 L9 -12 L5 -18 L29 -9 L16 -10 L22 -6Z", PAPER)
        a.end()
    f("M114 84 L120 99 L123 107 L117 104Z M126 82 L123 97 L129 90Z")
    f("M55 115 L69 118 L62 120Z M82 126 L108 115 L97 124Z M150 116 L164 111 L157 116Z", "#6e5b54")


def marshal_muzzle(a):
    f, l = a.path, a.line
    if a.m == "calm":
        f("M97 153 L106 142 L135 138 L145 141 L154 150 L135 145 L111 148Z")
        f("M111 152 L141 148 L125 157Z", "#9e856e")
    else:
        f("M96 151 Q102 135 126 135 L145 137 Q156 144 154 160 L146 166 L115 159 L102 162Z", MOUTH, 4.8)
        f("M101 151 L109 144 L146 144 L152 155 L126 152 L108 156Z")
        f("M105 145 L117 139 L144 140 L149 146 L137 144 L135 149 L125 148 L123 143Z", PAPER)
        f("M109 156 Q121 146 134 155 L142 155 L149 163Z", "#ef7164")
        l("M94 147 L99 137 L109 133", 4)
    f("M110 119 L121 102 L133 106 L147 114 L164 118 L146 135 L135 142 L121 132Z", "#efe1bf")
    f("M110 119 L120 104 L125 108 L122 117 L134 122Z", "#bda78a")
    f("M127 115 L128 103 L142 114 L154 116 L145 123Z", PAPER)
    f("M124 125 L137 119 L158 118 Q166 120 160 128 L144 140 L134 137Z", "#c7795b", 4.2)
    f("M130 125 L141 122 L158 121 L153 126 L140 128Z", "#ffbd8a")
    f("M130 130 L143 133 L148 130 L145 137 L139 137Z M142 137 L143 144 L138 144Z")
    f("M105 125 L114 121 L113 125Z M112 130 L118 126 L120 130Z M161 132 L166 129 L167 132Z")
    whiskers(a, ((102, 127, 57, 108, 6, 122), (99, 133, 53, 127, 5, 158),
                 (96, 141, 58, 147, 29, 185), (166, 123, 177, 111, 201, 110),
                 (168, 130, 185, 124, 205, 135), (166, 137, 186, 139, 202, 157)),
             "#e6e0cf")


def thimble(a):
    greatcoat(a)
    pose(a, 2)
    for far in (True, False):
        a.group("translate(155 85) scale(-.76 .77)" if far else "translate(50 92) scale(.88 .83)")
        mouse_ear(a, -12 if a.m == "angry" else 7, "#b49a80", "#e59c76", "#8d4738")
        a.end()
    marshal_fur(a)
    thimble_cap(a)
    marshal_eyes(a)
    marshal_muzzle(a)
    a.end()


def medic_scarf(a):
    f, l = a.path, a.line
    f("M-6 212 V184 L33 156 L132 151 L201 184 L205 211Z", "#67626d", 6.8)
    f("M158 170 L188 183 L173 181 L194 196 L165 191 L144 211 L109 213Z M-4 191 L22 172 L16 189 L27 184 L19 205Z", "#ada3a0")
    f("M143 186 L166 199 L164 187 L182 208 L121 211Z", "#d8c8b8")
    f("M19 147 Q30 125 56 128 L152 147 L174 164 L161 187 L139 195 L124 207 L85 211 L60 196 L34 211 L8 206 L21 182Z", "#358448", 6.6)
    f("M26 153 L47 165 L96 171 L145 155 L163 170 L152 182 L117 189 L88 181 L107 194 L93 192 L119 203 L82 205 L51 186 L22 196 L39 182Z", "#1c4939")
    f("M25 149 L41 140 L80 165 L42 158 L56 173 L27 164Z M73 171 L125 182 L149 172 L139 184 L118 184 L129 190 L106 186Z M70 191 L103 201 L83 201Z", "#74be5c")
    l("M39 169 L65 191 L80 190 M153 161 L145 174", 4)
    f("M67 169 L80 177 L72 194 L68 193 L73 179Z M85 179 L94 184 L90 198 L84 196 L89 185Z M139 185 L150 177 L145 191Z", "#173628")
    a.group("translate(44 179) rotate(-12)")
    f("M-22 -19 L16 -21 L22 -15 V16 L16 21 H-17 L-22 17Z", "#343344", 5)
    f("M-16 -15 H16 V15 H-16Z", PAPER)
    f("M-5 -12 H5 V-5 H13 V5 H5 V12 H-5 V5 H-13 V-5 H-5Z", "#2f8f57")
    a.end()


def black_ear(a, transform):
    a.group(transform)
    f = a.path
    f("M-15 15 Q-43 -1 -42 -37 Q-41 -64 -16 -63 Q8 -65 19 -42 Q28 -25 18 -6 L5 8Z", "#27232e", 6.5)
    f("M-35 -26 Q-41 -57 -15 -58 Q6 -58 13 -40 L3 -43 L4 -33 L-14 -45 L-25 -41Z", "#514957")
    f("M-29 -15 Q-31 -47 -13 -46 Q3 -42 11 -18 L-3 -21 L-6 -9 L-20 -3Z")
    f("M-32 -43 Q-27 -57 -10 -54 L-4 -51 L-17 -52Z M3 -50 L11 -45 L13 -39Z", "#92818a")
    f("M-21 -20 L-17 -38 L-4 -24 L-13 -26 L-10 -12Z", "#623e4e")
    a.end()


def winter_coat(a):
    f = a.path
    face = ("M33 86 L38 49 Q53 21 89 22 L77 12 L103 17 L100 9 L127 22 L136 16 L142 31 "
            "Q165 39 169 75 L175 95 L191 115 L181 135 L157 152 L145 170 L126 183 "
            "L106 181 L92 172 L81 175 L84 168 L53 163 L62 158 L29 149 L43 142 L14 133 "
            "L29 123 L11 115 L29 103 L17 93Z")
    f(face, "#8c8387")
    a.clip("scruff", face)
    f("M18 120 L37 74 L33 42 L79 14 L61 42 L82 35 L63 70 L92 76 L73 107 L94 161 L142 181 L130 201 L25 159Z", "#514958")
    f("M12 90 L42 89 L35 102 L59 93 L45 114 L22 116 L37 108Z M22 136 L62 125 L59 116 L85 125 L73 135 L87 155 L99 166 L66 156 L76 156 L44 143Z", "#b7aaa2")
    f("M51 53 L73 26 L93 26 L79 18 L105 21 L101 11 L133 27 L135 20 L148 33 L176 52 L183 95 L197 113 L175 147 L145 176 L121 188 L94 172 L62 155 L79 153 L41 137 L60 135 L38 126 L59 117 L54 93 L62 78 L49 83 L65 60Z", "#eddfcc")
    f("M50 60 L72 32 L71 50 L91 26 L85 46 L99 42 L90 56 L96 72 L71 77 L65 104 L94 123 L66 129 L71 142 L108 171 L132 173 L148 157 L178 133 L160 171 L130 190 L111 181 L79 165 L82 157 L57 144 L68 146 L48 131 L59 127 L48 121 L45 77Z", "#aba0a1")
    f("M90 61 L107 35 L103 39 L103 22 L119 31 L113 24 L140 31 L161 48 L150 47 L162 65 L134 57 L141 70 L121 78 L117 104 L109 83 L99 75 L103 59Z M63 116 L87 120 L75 126 L92 130 L65 128 L54 121Z", PAPER)
    f("M51 71 L72 68 L97 70 L120 90 L114 116 L81 124 L62 114 L65 120 L45 108 L51 101 L41 96 L54 91Z M130 84 L158 59 L166 65 L177 99 L155 109 L136 102Z", "#4a3d48")
    f("M60 104 L80 110 L107 99 L112 112 L98 118 L78 119Z M138 90 L169 80 L159 104Z")
    a.end()
    a.line(face, 6.8)


def panic(a):
    f, l = a.path, a.line
    for far, x, y, sx in ((False, 59, 93, 1.19), (True, 168, 85, -.79)):
        eye(a, x, y, sx, 1.08, "panic", "#69473b",
            (18 if far else 23, -3, 7.5))
        a.group(f"translate({x} {y}) scale({sx} 1)")
        f("M-9 -18 L-3 -29 L11 -32 L9 -35 Q29 -35 36 -48 L41 -38 L35 -30 L15 -26 L-2 -23Z")
        f("M1 12 L12 20 L27 24 L16 26 L7 21Z", "#6e5e63")
        a.end()
    f("M94 39 Q112 26 136 40 L114 35Z M110 46 L134 44 L128 40Z", "#ab948a")
    l("M52 80 L47 86 M81 125 L91 126", 3.4)
    f("M45 100 Q59 116 50 121 Q44 125 40 119 Q36 115 45 100Z", "#65cce8", 3.8)
    f("M46 106 L50 114 L47 117Z", PAPER)


def long_snout(a):
    f = a.path
    f("M82 133 Q93 119 123 123 L156 134 L146 165 L133 176 L113 172 L99 156Z", "#dfcfc0", 4.6)
    f("M85 133 Q92 121 117 123 L156 132 Q145 150 135 165 Q117 177 103 156Z", MOUTH, 5)
    f("M94 137 L114 134 L148 135 L139 156 L115 148 L105 152Z")
    f("M107 155 Q111 143 123 148 Q132 146 137 156 Q125 177 107 155Z", "#e56067")
    f("M115 151 L123 151 L129 158Z", "#ff9280")
    f("M91 130 L105 124 L148 131 L146 138 L127 136 L119 143 L114 134 L105 133 L102 138Z", PAPER)
    f("M80 137 L81 125 L96 123 L86 130Z M95 156 L112 169 L102 167Z")
    f("M106 121 L116 103 L120 81 L130 76 L147 94 L177 102 L188 115 L176 133 L153 139 L132 131Z", "#dfd0c3")
    f("M107 119 L119 100 L120 85 L128 77 L136 96 L161 110 L169 126 L145 122 L150 128 L124 118Z", PAPER)
    f("M131 96 L143 112 L153 115 L144 107 L167 113 L156 104Z M99 122 L126 116 L118 123 L145 128 L151 135 L117 127Z", "#bea99c")
    f("M106 123 L130 128 L161 136 L181 122 L179 133 L161 142 L134 135Z")
    f("M99 127 L111 118 L103 119 L115 110 L94 119Z M106 106 L100 112 L92 113Z", "#f9f1df")
    f("M153 113 L167 102 L187 104 Q199 107 192 120 L175 134 L162 131 L152 119Z", "#f37e82", 5.2)
    f("M157 117 L169 109 L187 107 L193 113 L179 111 L170 119Z", "#ffb3a3")
    f("M161 120 L172 122 L177 118 L186 114 L182 123 L175 131 L168 129Z", "#af3758")
    f("M164 113 L171 107 L182 107 L175 111Z", PAPER)
    f("M123 113 L128 109 L130 114Z M132 121 L134 117 L139 120Z M140 116 L143 112 L146 115Z")


def possum(a):
    medic_scarf(a)
    pose(a, 5)
    black_ear(a, "translate(145 57) scale(-.73 .84) rotate(-7)")
    winter_coat(a)
    black_ear(a, "translate(49 80) rotate(-6)")
    panic(a)
    long_snout(a)
    a.end()


def portrait(draw, ground, mood) -> bytes:
    a = Drawing(ground)
    a.m = mood
    draw(a)
    return a.svg()


def expressions(draw, ground, *moods):
    return {mood: partial(portrait, draw, ground, mood) for mood in moods}


FACES = {
    "king_ringtail": expressions(king_ringtail, "#7fa03a", "calm", "angry", "uneasy", "glad"),
    "jinx": expressions(jinx, "#bcd9ea", "calm", "uneasy", "glad"),
    "zip": expressions(zip_face, "#20365c", "calm", "uneasy", "glad", "angry"),
    "flicker": expressions(flicker, "#6a4bb0", "calm", "glad"),
    "thimble": expressions(thimble, "#d98c8c", "calm", "angry"),
    "possum": expressions(possum, "#7a5636", "calm"),
}
