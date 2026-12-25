# SPDX-License-Identifier: MIT OR Apache-2.0
"""Draw the offline cases' schematics: docs/offline/fig/*.svg.

    python tools/figures/offline.py

One schematic a case of docs/offline/offline-cases.md, in the shared style of style.py. The
cast is made up (placeholder callsigns N0CALL to N4CALL, example domains), so the pictures can
go into videos and web pages. Nothing in a picture says how far a case is tested: that changes,
and the text keeps it. Standard library only.
"""

from __future__ import annotations

from pathlib import Path

from style import FAINT, HAIR, INK, MUTED, ROLES, Fig, Point

OUT = Path(__file__).resolve().parent.parent.parent / "docs" / "offline" / "fig"

W = 1000

# the cast, the same in every picture
HOME = "north.example"
OTHER = "south.example"
GW_A = "N1CALL-10"
GW_B = "N2CALL-5"
ANA = "Ana, N0CALL"
BEN = "Ben, N3CALL"


# -- nodes -----------------------------------------------------------------------------------------


def node(
    f: Fig,
    at: tuple[float, float],
    role: str,
    title: str,
    rows: list[str] | None = None,
    *,
    w: float = 170,
    h: float = 64,
    icon: str | None = None,
) -> tuple[float, float, float, float]:
    """A box with its top-left corner at `at`; returns its (left, top, right, bottom)."""
    x, y = at
    f.box(
        x,
        y,
        w,
        h,
        role,
        title=title,
        rows=rows or [],
        center=True,
        size=12,
        title_size=14,
    )
    # an icon only where the centred title leaves it room
    if icon and (w - len(title) * 8.6) / 2 >= 32:
        f.icon(icon, x + 10, y + 10, ROLES[role][1])
    return (x, y, x + w, y + h)


def mid_top(b: tuple[float, float, float, float]) -> Point:
    return ((b[0] + b[2]) / 2, b[1])


def mid_bottom(b: tuple[float, float, float, float]) -> Point:
    return ((b[0] + b[2]) / 2, b[3])


def mid_left(b: tuple[float, float, float, float]) -> Point:
    return (b[0], (b[1] + b[3]) / 2)


def mid_right(b: tuple[float, float, float, float]) -> Point:
    return (b[2], (b[1] + b[3]) / 2)


def frame(f: Fig, area: tuple[float, float, float, float], head: str) -> None:
    """A step of a story: a light panel with its heading."""
    x, y, w, h = area
    f.rect(x, y, w, h, "#fbfcfe", HAIR, rx=12, sw=1.2)
    f.text(x + 16, y + 28, head, size=14.5, weight=700)


def zone(f: Fig, area: tuple[float, float, float, float], label: str) -> None:
    """A dashed area: a region or a computer."""
    x, y, w, h = area
    f.rect(x, y, w, h, "#ffffff", FAINT, rx=14, sw=1.3, dash="6 5")
    f.text(x + 14, y + 22, label, size=12.5, weight=650, color=MUTED)


def foot(f: Fig, y: float, rows: list[str]) -> None:
    f.lines(24, y, rows, size=13, color=MUTED)


def legend(f: Fig, y: float, kinds: list[str]) -> None:
    words = {
        "radio": "Over the air",
        "internet": "Internet",
        "fail": "Internet cut",
        "local": "On one computer or its Wi-Fi",
        "smtp": "Ordinary email",
    }
    f.legend(y, [(k, words[k]) for k in kinds])


def ordinary(f: Fig, x: float, y: float, w: float = 170) -> tuple[float, float, float, float]:
    return node(f, (x, y), "mail", "A relative", ["ordinary email"], w=w, icon="envelope")


# -- case 1: the user has no Internet --------------------------------------------------------------


def case_no_internet() -> None:
    f = Fig(
        W,
        560,
        "Case 1. You have no Internet: the radio is enough",
        "Your client calls any gateway by radio; "
        "the gateway carries your mail to your post office.",
    )
    zone(f, (20, 80, 300, 380), "Where you are: no Internet")
    ana = node(f, (70, 300), "client", ANA, ["RadioPost client", "radio and modem"], w=200, h=78)
    f.badge(170, 410, "keeps its gateway list", "client")
    gw = node(
        f, (410, 300), "gateway", GW_A, ["any RadioPost gateway"], w=190, h=78, icon="antenna"
    )
    po = node(f, (410, 110), "po", "Your post office", [HOME], w=190, h=64, icon="server")
    rel = ordinary(f, 760, 110)
    f.link([mid_right(ana), mid_left(gw)], "radio", both=True, label="HF or VHF", dy=-10)
    f.link([mid_top(gw), mid_bottom(po)], "internet", both=True, label="HTTPS", dx=34, dy=4)
    f.link([mid_right(po), mid_left(rel)], "smtp", both=True, label="email", dy=-10)
    f.text(505, 420, "checks your credential itself,", size=12, color=MUTED, anchor="middle")
    f.text(505, 436, "with no Internet needed for that", size=12, color=MUTED, anchor="middle")
    foot(
        f,
        492,
        [
            "Your address is an ordinary email address. Anyone with email writes to it; "
            "you read and answer by radio.",
        ],
    )
    legend(f, 532, ["radio", "internet", "smtp"])
    f.save(OUT / "case-01-no-internet.svg")


# -- case 2: the gateway loses the Internet --------------------------------------------------------


def case_gateway_cut() -> None:
    f = Fig(
        W,
        640,
        "Case 2. Your gateway loses the Internet",
        "Copies placed ahead, a queue for what you send, and mail between its own users.",
    )
    xs = [20, 347, 674]
    heads = ["1. Before: copies placed", "2. During: the gateway serves", "3. After: it reports"]
    for x, head in zip(xs, heads, strict=True):
        frame(f, (x, 74, 306, 470), head)

    def nodes(x: float) -> tuple[tuple[float, ...], tuple[float, ...], tuple[float, ...]]:
        po = node(f, (x + 63, 108), "po", "Your post office", [HOME], w=180, h=60)
        gw = node(f, (x + 68, 270), "gateway", GW_A, ["your usual gateway"], w=170, h=60)
        ana = node(f, (x + 16, 440), "client", ANA, [], w=125, h=46)
        ben = node(f, (x + 165, 440), "client", BEN, [], w=125, h=46)
        return po, gw, ana, ben

    po, gw, _a, _b = nodes(xs[0])
    f.link(
        [mid_bottom(po), mid_top(gw)],
        "internet",
        label="copies of new mail",
        dx=6,
        dy=4,
        anchor="start",
        at=0.45,
    )
    f.badge(mid_bottom(gw)[0], 364, "3 copies held for Ana", "gateway")

    po, gw, ana, ben = nodes(xs[1])
    f.link([mid_bottom(po), mid_top(gw)], "fail", head=False)
    f.cross(mid_top(gw)[0], 218)
    f.badge(mid_bottom(gw)[0], 364, "2 queued, 1 local", "gateway")
    f.link([(ana[0] + 30, ana[1]), (ana[0] + 30, 300), (gw[0], 300)], "radio", both=True)
    f.link([(ben[2] - 30, ben[1]), (ben[2] - 30, 300), (gw[2], 300)], "radio", both=True)
    f.text(
        xs[1] + 153,
        400,
        "Ana gets her 3 copies;",
        size=11.5,
        weight=600,
        anchor="middle",
        halo=True,
        color=INK,
    )
    f.text(
        xs[1] + 153,
        415,
        "her note to Ben waits for him",
        size=11.5,
        weight=600,
        anchor="middle",
        halo=True,
        color=INK,
    )

    po, gw, _a, _b = nodes(xs[2])
    f.link(
        [mid_top(gw), mid_bottom(po)],
        "internet",
        label="report and queue",
        dx=6,
        dy=4,
        anchor="start",
        at=0.55,
    )
    f.badge(mid_bottom(gw)[0], 364, "queue empty", "gateway")

    foot(
        f,
        576,
        [
            "A dead post office looks the same to a gateway as an Internet cut: "
            "it queues and reports later either way.",
        ],
    )
    legend(f, 616, ["radio", "internet", "fail"])
    f.save(OUT / "case-02-gateway-cut.svg")


# -- case 3: a whole area cut off, forwarding by radio ---------------------------------------------


def case_forwarding() -> None:
    f = Fig(
        W,
        560,
        "Case 3. A whole area loses the Internet: gateways forward by radio",
        "The gateway with no Internet hands its queue to a partner that has the Internet, "
        "in a window.",
    )
    zone(f, (20, 80, 430, 370), "Area with no Internet")
    zone(f, (520, 80, 460, 370), "An area with the Internet")
    ana = node(f, (50, 340), "client", ANA, ["at a shelter"], w=160, h=60)
    gwb = node(f, (250, 200), "gateway", GW_B, ["no Internet"], w=170, h=60, icon="antenna")
    gwa = node(f, (560, 200), "gateway", GW_A, ["its partner"], w=170, h=60, icon="antenna")
    po = node(f, (780, 110), "po", "Ana's post office", [HOME], w=190, h=60, icon="server")
    rel = ordinary(f, 790, 330)
    f.link([mid_top(ana), (130, 230), mid_left(gwb)], "radio", both=True)
    f.link(
        [(gwb[2], 222), (gwa[0], 222)],
        "radio",
        label=["HF, in the partner's window", "(for example hourly at :15)"],
        dy=-30,
    )
    f.link([(gwa[0], 244), (gwb[2], 244)], "radio", label="replies come back", dy=24)
    f.link([mid_right(gwa), (760, 230), (760, 140), mid_left(po)], "internet", both=True)
    f.link([mid_bottom(po), mid_top(rel)], "smtp", both=True)
    f.cross(205, 135)
    f.text(227, 140, "no Internet here", size=12.5, weight=600, color=MUTED)
    foot(
        f,
        490,
        [
            "Each message keeps its author's signature: the partner can carry it "
            "but cannot change it. "
            "The post office",
            "names the partner for mail coming in, so replies find the area with no Internet.",
        ],
    )
    legend(f, 546, ["radio", "internet", "smtp"])
    f.save(OUT / "case-03-forwarding.svg")


# -- case 4: station to station --------------------------------------------------------------------


def case_p2p() -> None:
    f = Fig(
        W,
        430,
        "Case 4. Station to station: no gateway, no Internet",
        "Two clients exchange mail directly; each checks the other's credential on its own.",
    )
    ana = node(f, (80, 110), "client", ANA, ["calls"], w=200, h=70)
    ben = node(f, (720, 110), "client", BEN, ["listens"], w=200, h=70)
    f.link(
        [mid_right(ana), mid_left(ben)],
        "radio",
        both=True,
        label=["mail, forms and files both ways", "signed, never encrypted"],
        dy=-12,
    )
    po = node(
        f,
        (405, 250),
        "po",
        "Their post offices",
        ["later, with the Internet"],
        w=190,
        h=64,
        icon="server",
    )
    f.link(
        [mid_bottom(ana), (180, 282), mid_left(po)],
        "internet",
        label="session report",
        at=0.7,
        dy=-8,
    )
    f.link([mid_bottom(ben), (820, 282), mid_right(po)], "internet", head=True, at=0.7)
    foot(
        f,
        370,
        [
            "Both stations need to be on the same frequency at the same time. The report "
            "keeps both post offices' records whole;",
            "the mail itself has already arrived.",
        ],
    )
    legend(f, 418, ["radio", "internet"])
    f.save(OUT / "case-04-station-to-station.svg")


# -- case 5: the post office's server fails; the standby takes over --------------------------------


def case_standby() -> None:
    f = Fig(
        W,
        600,
        "Case 5. The post office's server fails: a standby takes over",
        "A second server at another company keeps a fresh copy; the operator switches DNS to it.",
    )
    frame(f, (20, 74, 470, 440), "1. Every day")
    frame(f, (510, 74, 470, 440), "2. The main server is gone")

    # every day
    main = node(f, (40, 130), "po", "Main server", [HOME], w=170, h=64, icon="server")
    sb = node(f, (290, 130), "neutral", "Standby", ["another company"], w=170, h=64, icon="server")
    f.link(
        [mid_right(main), mid_left(sb)],
        "internet",
        label=["files every hour,", "mailboxes nightly"],
        dy=58,
        size=11.5,
    )
    gw = node(f, (140, 330), "gateway", GW_A, [], w=180, h=50)
    f.link(
        [mid_top(gw), (mid_top(gw)[0], 260), (mid_bottom(main)[0], 260), mid_bottom(main)],
        "internet",
        both=True,
    )
    f.text(
        255,
        290,
        "DNS names the main server",
        size=12,
        weight=600,
        color=MUTED,
        anchor="middle",
        halo=True,
    )
    f.text(40, 440, "Chosen accounts: recent mail copied", size=12, color=MUTED)
    f.text(40, 456, "every hour too, not only nightly.", size=12, color=MUTED)

    # take-over
    main2 = node(f, (540, 130), "warn", "Main server", ["down"], w=180, h=64, icon="server")
    sb2 = node(f, (770, 130), "po", "Standby", ["now the post office"], w=180, h=64, icon="server")
    f.cross(mid_right(main2)[0] + 25, mid_right(main2)[1])
    gw2 = node(f, (770, 330), "gateway", GW_A, [], w=180, h=50)
    f.link([mid_top(gw2), mid_bottom(sb2)], "internet", both=True)
    f.number(560, 290, "1")
    f.text(578, 294, "operator runs take-over", size=12, weight=600)
    f.number(560, 320, "2")
    f.text(578, 324, "and points DNS at it", size=12, weight=600)
    f.text(540, 440, "Same key, same addresses, same", size=12, color=MUTED)
    f.text(540, 456, "credentials: users change nothing.", size=12, color=MUTED)

    foot(
        f,
        546,
        [
            "Take-over refuses while the main server still answers, and the main server stays "
            "stopped if it comes back",
            "and finds DNS naming the standby. Meanwhile gateways queue, as in Case 2.",
        ],
    )
    legend(f, 590, ["internet"])
    f.save(OUT / "case-05-standby.svg")


# -- case 6: recent mail held at another post office -----------------------------------------------


def case_held() -> None:
    f = Fig(
        W,
        560,
        "Case 6. Your post office is down: read recent mail at another one",
        "An independent post office holds the last 7 days of your mail, sealed so "
        "only your devices "
        "open it.",
    )
    frame(f, (20, 74, 470, 400), "1. While home answers")
    frame(f, (510, 74, 470, 400), "2. While home is down")

    home = node(f, (40, 130), "po", "Home post office", [HOME], w=180, h=64, icon="server")
    hold = node(f, (300, 130), "neutral", "Holder", [OTHER], w=160, h=64, icon="server")
    f.link(
        [mid_left(hold), mid_right(home)], "internet", label=["asks", "hourly"], dy=52, size=11.5
    )
    f.text(
        230,
        250,
        "sealed copies, 7 days, 50 MB",
        size=12,
        weight=600,
        anchor="middle",
        color=INK,
        halo=True,
    )
    ana = node(f, (145, 360), "client", ANA, ["opted in"], w=180, h=60)
    f.link([mid_top(ana), mid_bottom(home)], "internet", both=True)

    home2 = node(
        f, (540, 130), "warn", "Home post office", ["cannot be reached"], w=190, h=64, icon="server"
    )
    hold2 = node(f, (770, 130), "neutral", "Holder", [OTHER], w=180, h=64, icon="server")
    ana2 = node(f, (770, 360), "client", ANA, ["Held at folder"], w=180, h=60)
    f.link(
        [mid_top(ana2), mid_bottom(hold2)],
        "internet",
        label=["same credential", "opens the copies"],
        dx=10,
        dy=4,
        anchor="start",
        size=11.5,
    )
    f.link([(mid_top(ana2)[0] - 60, mid_top(ana2)[1]), mid_bottom(home2)], "fail", head=False)
    f.cross(705, 280)

    foot(
        f,
        506,
        [
            "The holder's operators keep bytes they cannot read. The copies roll on; "
            "when home answers again the folder hides.",
        ],
    )
    legend(f, 544, ["internet", "fail"])
    f.save(OUT / "case-06-held-copies.svg")


# -- case 7: the post office's Internet comes and goes ---------------------------------------------


def case_intermittent() -> None:
    f = Fig(
        W,
        520,
        "Case 7. The Internet comes and goes: mail waits, credentials renew",
        "Mail out waits for the Internet; a credential that lapsed while it was down still renews.",
    )
    # Mail out
    f.panel(20, 74, 960, 150, "Mail out at the post office")
    f.box(
        40,
        110,
        200,
        90,
        "po",
        title="Mail out",
        rows=["waits, retried", "every 20 seconds"],
        center=True,
        size=12,
        title_size=14,
    )
    f.link([(240, 155), (420, 155)], "fail", head=False, label="Internet cut", dy=-22)
    f.cross(330, 155)
    f.box(
        420,
        110,
        170,
        90,
        "mail",
        title="Other mail servers",
        rows=["ordinary email"],
        center=True,
        size=12,
        title_size=14,
    )
    f.lines(
        620,
        124,
        [
            "When the Internet returns after hours,",
            "each waiting message goes once.",
            "The operator can Hold, Retry or Drop any message;",
            "an unheld one is given up after 3 days.",
        ],
        size=12.5,
        color=MUTED,
    )

    # the credential's timeline
    f.panel(20, 246, 960, 200, "A user's credential")
    x0, x90, x120 = 60, 660, 900
    y = 360
    scale = (x90 - x0) / 90
    x60 = x0 + 60 * scale
    f.rect(x0, y - 14, x60 - x0, 28, ROLES["client"][0], ROLES["client"][1], rx=4)
    f.text(
        (x0 + x60) / 2,
        y + 5,
        "valid",
        size=12.5,
        weight=650,
        anchor="middle",
        color=ROLES["client"][1],
    )
    f.rect(x60, y - 14, x90 - x60, 28, "#dbeafe", ROLES["client"][1], rx=4)
    f.text(
        (x60 + x90) / 2,
        y + 5,
        "renews at any contact",
        size=12.5,
        weight=650,
        anchor="middle",
        color=ROLES["client"][1],
    )
    f.rect(x90, y - 14, x120 - x90, 28, ROLES["gateway"][0], ROLES["gateway"][1], rx=4, dash="5 3")
    f.text(
        (x90 + x120) / 2,
        y + 5,
        "expired, still renews",
        size=12.5,
        weight=650,
        anchor="middle",
        color=ROLES["gateway"][1],
    )
    for x, s in [(x0, "day 0"), (x60, "day 60"), (x90, "day 90"), (x120, "day 120")]:
        f.add(
            f'<path d="M {x:.1f} {y + 18} L {x:.1f} {y + 26}" stroke="{MUTED}" stroke-width="1.2"/>'
        )
        f.text(x, y + 42, s, size=12, color=MUTED, anchor="middle")
    f.text(
        x0,
        300,
        "Renewal needs no code and no visit to the operator, by Internet or "
        "through any gateway by radio.",
        size=12.5,
        color=INK,
    )
    f.text(x0, 318, "Past day 120 the device enrolls again.", size=12.5, color=INK)

    foot(
        f,
        480,
        [
            "The same holds when the user's own Internet or power was out: the post office "
            "cannot tell the two apart, and does not need to."
        ],
    )
    legend(f, 508, ["fail"])
    f.save(OUT / "case-07-intermittent.svg")


# -- case 8: the off-grid station ------------------------------------------------------------------


def case_station() -> None:
    f = Fig(
        W,
        600,
        "Case 8. A whole post office on one computer, with no Internet at all",
        "RadioPost Gateway runs the post office inside it; "
        "users reach it by radio or on its Wi-Fi.",
    )
    zone(f, (300, 80, 400, 330), "The station's computer")
    po = node(
        f,
        (340, 120),
        "po",
        "Post office",
        ["inside the gateway", "codes, users, backups"],
        w=320,
        h=80,
        icon="server",
    )
    gw = node(
        f,
        (340, 250),
        "gateway",
        "RadioPost Gateway",
        ["Aether, the radio"],
        w=320,
        h=64,
        icon="antenna",
    )
    f.link([mid_top(gw), mid_bottom(po)], "local", both=True)
    f.text(320, 372, "signed-in accounts for users", size=12, color=MUTED)
    f.text(320, 388, "with no computer of their own", size=12, color=MUTED)

    far = node(f, (60, 250), "client", ANA, ["miles away, by radio"], w=190, h=64)
    f.link([mid_right(far), mid_left(gw)], "radio", both=True)
    near = node(f, (790, 120), "client", BEN, ["a laptop on the Wi-Fi"], w=190, h=64)
    f.link(
        [mid_left(near), mid_right(po)],
        "local",
        both=True,
        label=["finds it as", "a station near me"],
        dy=-34,
        size=11.5,
    )
    f.link([(near[0] + 40, near[3]), (near[0] + 40, 282), mid_right(gw)], "local", both=True)
    f.text(842, 236, "mail with no radio", size=12, weight=600, color=MUTED)
    usb = node(f, (790, 320), "neutral", "Backup folder", ["sealed, once a day"], w=190, h=60)
    f.link([(620, gw[3]), (620, 350), mid_left(usb)], "local")

    foot(
        f,
        450,
        [
            "Users enroll by radio or on the Wi-Fi, and check the post office's key by its "
            "fingerprint on the station's card.",
            "Mail stays among the station's users, unless a radio link (Case 10) carries it "
            "to another post office.",
            "No domain in public DNS, no mail server, no certificate, no server on the Internet.",
        ],
    )
    legend(f, 560, ["radio", "local"])
    f.save(OUT / "case-08-off-grid-station.svg")


# -- case 9: enrolling by radio --------------------------------------------------------------------


def case_enroll() -> None:
    f = Fig(
        W,
        470,
        "Case 9. Joining a post office by radio",
        "A new user applies over the air; with a code from the operator, "
        "the credential comes back in the same call.",
    )
    ana = node(f, (40, 120), "client", ANA, ["new, no account"], w=190, h=70)
    gw = node(f, (405, 120), "gateway", GW_A, [], w=190, h=70, icon="antenna")
    po = node(f, (770, 120), "po", "Post office", [HOME], w=190, h=70, icon="server")
    f.link([(ana[2], 142), (gw[0], 142)], "radio", label="1. application, signed", dy=-10)
    f.link([(gw[0], 170), (ana[2], 170)], "radio", label="3. credential + key", dy=26)
    f.link([(gw[2], 142), (po[0], 142)], "internet", label="2. passed on", dy=-10)
    f.link([(po[0], 170), (gw[2], 170)], "internet")
    f.panel(40, 240, 430, 130, "4. Ana checks the key by hand")
    f.lines(
        56,
        290,
        [
            "The client shows the post office key's fingerprint.",
            "Ana compares it with the station's printed card,",
            "its web page, or the operator's voice.",
        ],
        size=12.5,
        color=MUTED,
    )
    f.panel(530, 240, 430, 130, "The code is never sent")
    f.lines(
        546,
        290,
        [
            "A code from the operator is proven, not spoken:",
            "a listener learns nothing that lets them join",
            "in Ana's place. No code: the operator decides later.",
        ],
        size=12.5,
        color=MUTED,
    )
    foot(
        f,
        412,
        [
            "Nothing on the air is secret or needs to be: the application carries a public "
            "key, and the credential is signed."
        ],
    )
    legend(f, 452, ["radio", "internet"])
    f.save(OUT / "case-09-enroll-by-radio.svg")


# -- case 10: two cut-off post offices linked by radio ---------------------------------------------


def case_link() -> None:
    f = Fig(
        W,
        560,
        "Case 10. Two post offices with no Internet exchange mail by radio",
        "Mail for the other post office tries the Internet first, then goes by radio in the "
        "partner's window.",
    )
    zone(f, (20, 80, 440, 340), "Station A, no Internet")
    zone(f, (540, 80, 440, 340), "Station B, no Internet")
    pa = node(f, (60, 120), "po", "Post office", [HOME], w=180, h=60, icon="server")
    ga = node(f, (250, 250), "gateway", GW_A, ["calls in each window"], w=180, h=64, icon="antenna")
    ua = node(f, (50, 320), "client", ANA, [], w=150, h=46)
    pb = node(f, (760, 120), "po", "Post office", [OTHER], w=180, h=60, icon="server")
    gb = node(f, (570, 250), "gateway", GW_B, ["answers"], w=180, h=64, icon="antenna")
    ub = node(f, (790, 320), "client", BEN, [], w=150, h=46)
    f.link([mid_bottom(pa), (150, 282), mid_left(ga)], "local", both=True)
    f.link([mid_bottom(pb), (850, 282), mid_right(gb)], "local", both=True)
    f.link([(ua[2], 343), (ga[0] + 30, ga[3])], "radio", both=True)
    f.link([(ub[0], 343), (gb[2] - 30, gb[3])], "radio", both=True)
    f.link(
        [mid_right(ga), mid_left(gb)],
        "radio",
        both=True,
        label=["both directions", "in one session"],
        dy=-12,
    )
    f.text(500, 330, "keys checked on the air", size=12, weight=600, color=MUTED, anchor="middle")
    f.text(500, 346, "by typed fingerprints", size=12, weight=600, color=MUTED, anchor="middle")
    foot(
        f,
        456,
        [
            "Each operator sets the link once at the desk: the other domain, its key's "
            "fingerprint, its gateway and its window.",
            "Mail waits 15 minutes for the Internet, then goes by radio; whichever road "
            "arrives first wins, and nothing is filed twice.",
        ],
    )
    legend(f, 530, ["radio", "local"])
    f.save(OUT / "case-10-post-office-link.svg")


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    case_no_internet()
    case_gateway_cut()
    case_forwarding()
    case_p2p()
    case_standby()
    case_held()
    case_intermittent()
    case_station()
    case_enroll()
    case_link()


if __name__ == "__main__":
    main()
