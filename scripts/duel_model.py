# SPDX-License-Identifier: GPL-3.0-or-later
"""A step model of a sword fight between the player and one to three guards.

It follows the rules of the combat design (docs/design/combat.md, sections 6.2,
6.3, 7 and 12) as study N1 modelled them (docs/reviews/v0.9.0-numbers.md,
section 3): a flat, open floor in two dimensions, time steps of 2 ms, at most
40 s per duel. Every figure is computed from the rules, not measured in the
game. The readings of the rules where N1's text is silent are named in the
review record docs/reviews/v0.11.0-duel-model.md.

Usage, from the repository root (standard library only):

    python3 scripts/duel_model.py table --contact 0.2175 --duels 150 --jobs 4
    python3 scripts/duel_model.py compare --contact 0.2175 --duels 150 --jobs 4
    python3 scripts/duel_model.py figures
    python3 scripts/duel_model.py wall --contact 0.195 --jobs 4

"table" prints the shares of won duels, "compare" adds N1's shares and the
differences, "figures" prints the fixed figures of design section 12, "wall"
the shares of an average player in the open and with his back to a wall
(design 12, the wall case). The wall command takes no --duels: it runs 150
duels for a share of 0 % or 100 %, else 600.
"""

import argparse
import dataclasses
import functools
import heapq
import math
import multiprocessing
import random
import sys
from concurrent.futures import ProcessPoolExecutor

DT = 0.002  # time step, s
EPS = 1e-9
MAX_TIME = 40.0  # longest duel, s

# The guard's blow (design 6.2).
PAUSE_MIN, PAUSE_MAX = 0.4, 0.8
WINDUP = 0.6
STRIKE = 0.15
RECOVERY = 0.8
STAGGER = 0.25
SLIDE = 0.5  # metres slid back in a stagger
HOLD = 1.0  # stand-off distance and the end of the approach, m
FIGHT_START = 2.0  # the guards start this far away; inside it the approach slows
RUN = 3.8  # m/s
FOLLOW = 1.4  # follow in the wind-up and the strike, m/s
WOUNDED_PACE = 0.75  # approach of a wounded guard (design 8)
TURN_RATE = 1.5  # rad/s in the wind-up and the strike
STRIKE_ARC = math.radians(60.0)
GUARD_REACH = 1.25
GUARD_DAMAGE = 50.0
PLACE_TOLERANCE = 0.3
SECOND_TOKEN_DELAY = 0.3
BODY = 0.6  # bodies stay this far apart

# Wound points (design 8).
LETHAL_POINTS = 6
SLASH_POINTS = {"militia": 3, "mail": 2}
THRUST_POINTS = 3

# The player's sword (design 4.1, 4.2 and 4.5) and block (design 7).
SLASH_CONTACT_N1 = 0.2175  # V4's plan, used by N1
SLASH_CONTACT = 0.195  # 0.9.0 (Q75)
SLASH_END = 0.52
SLASH_REACH = 1.6
THRUST_CONTACT = 0.51
THRUST_END = 0.73
THRUST_REACH = 1.75
BLOW_GATE = 0.55
BLOW_COST = 0.15
BLOCK_COST = 0.25
BLOCK_MIN = 0.25
BLOCK_DRAIN = 0.05  # per second held
BLOCK_NO_REGEN = 1.5
BLOCK_ARC = math.radians(60.0)
BROKEN_SHARE = 0.5
BLOCK_WALK = 0.5  # walking speed with the block up, times the normal speed
REGEN = 0.25  # times the stamina cap, per second

# The player's body (health.rs, player motor).
MAX_HP = 100.0
WALK = 3.0
ACCEL = 30.0
STEP_TO = 1.3  # a step back stops this far from the guard
INJURY = (  # below this share of health: speed multiplier, stamina cap
    (0.3, 0.6, 0.45),
    (0.55, 0.8, 0.7),
    (0.8, 0.95, 0.9),
)

# The player's answers (N1, record section 3).
POSE_SHOWS = 0.05
INPUT_DELAY = 0.05
VIEW_HALF = math.radians(45.0)
TURN_COST = 0.15
SECOND_TASK = 0.15
SECOND_TASK_WINDOW = 0.3
RT_FLOOR = 0.12
CUT_AFTER_CONTACT = 0.2
BLOCK_INTO_WINDUP = 0.35
SKILLS = {
    "skilled": (0.22, 0.03),
    "average": (0.28, 0.05),
    "novice": (0.38, 0.08),
}

# The wall case (design 12, Q79): the player's centre 0.3 m from the wall,
# his back against it, as in the game's test
# guards::tests::with_his_back_to_a_wall_two_and_three_guards_strike_from_his_sides.
BACK_TO_WALL = 0.3

START_BEARINGS = (0.0, math.radians(40.0), math.radians(-40.0))
FRONT_BEARINGS = (0.0, math.radians(35.0), math.radians(-35.0))


@dataclasses.dataclass(frozen=True)
class Setup:
    """One kind of duel. Defaults are N1's second run with an average player."""

    guards: int = 1
    tier: str = "militia"  # "militia" or "mail"
    layout: str = "places"  # "places" (design 6.3) or "front" (a corridor)
    tokens: str = "n1"  # "n1": two tokens from three guards on; "one"
    # "still", "block", "step", "held", "lead", or "both": steps back while
    # the step can still dodge the blow, else blocks (Duel.step_or_block).
    strategy: str = "step"
    skill: str = "average"
    contact: float = SLASH_CONTACT_N1
    on_places: bool = False  # start in the stand-off on the places
    fixed_pause: float | None = None
    answer_at: float | None = None  # a fixed answer, s after the wind-up starts
    cut: str = "after"  # "after": 0.2 s after his contact; "on_contact"
    thrust_on_mail: bool = True  # thrust a lone guard in mail
    lead: float = 0.0  # "lead": the block rises this long before contact
    hp: float = MAX_HP
    second_task: float = SECOND_TASK
    start: float = FIGHT_START  # how far away the guards start, m
    # Stand-off: hold 1.0 m first and walk round with the speed left (design
    # 6.2, "holds 1.0 m"). False: walk round first, as the first run of this
    # model did, which let a guard wind up from 0.7 to 0.9 m.
    hold_first: bool = True
    # Stand-off: False reads "holds 1.0 m" as closing in only, so a guard
    # gives no ground to a player who steps towards him (tried in S2).
    give_ground: bool = True
    late_block: bool = False  # a block that rises in the strike still counts
    # A straight wall behind the player: his centre stands this far from
    # its face at the start, m (BACK_TO_WALL: his back against it). No
    # body passes it and no place lies behind it (design 12, the wall case,
    # Q79, D15). None: the open floor.
    wall: float | None = None


@dataclasses.dataclass
class Result:
    won: bool
    dead: bool
    hits: int
    end: float
    log: list


def wrap(angle):
    """The angle in (-pi, pi]."""
    return math.atan2(math.sin(angle), math.cos(angle))


def injury(hp):
    """Speed multiplier and stamina cap at this health."""
    share = hp / MAX_HP
    for below, speed, cap in INJURY:
        if share < below:
            return speed, cap
    return 1.0, 1.0


def normal(rng, mean, spread):
    """A normal draw from rng.random() only, the same on every Python."""
    u1, u2 = rng.random(), rng.random()
    return mean + spread * math.sqrt(-2.0 * math.log(1.0 - u1)) * math.cos(
        2.0 * math.pi * u2
    )


class Guard:
    def __init__(self, gid, x, y, tier, slot, rng):
        self.gid = gid
        self.x, self.y = x, y
        self.facing = 0.0
        self.state = "approach"
        self.until = 0.0  # end of the timed state
        self.pause_end = math.inf
        self.points = 0
        self.tier = tier
        self.slot = slot
        self.rng = rng
        self.token = False
        self.ws = -math.inf  # start of the wind-up
        self.contact = -math.inf
        self.blow = 0
        self.parry_from = None  # the blow in which he took his last melee wound
        self.stagger_pending = False
        self.slide = (0.0, 0.0)


class Duel:
    def __init__(self, setup, seed):
        self.s = setup
        self.t = 0.0
        self.rt_rng = random.Random(seed * 16 + 15)
        self.px = self.py = 0.0
        self.vx = self.vy = 0.0
        self.view = 0.0
        self.hp = setup.hp
        self.speed, self.cap = injury(self.hp)
        self.stamina = self.cap
        self.block_up = False
        self.block_since = math.inf
        self.want_block = setup.strategy == "held"
        self.no_regen_until = -math.inf
        self.blow = None  # (target, kind, contact, end, landed)
        self.last_press = -math.inf
        self.last_answer = -math.inf
        self.answered = {}  # guard id -> (blow, time)
        self.dodge = {}  # "both": guard id -> the blow he steps back from
        self.block_for = set()  # "both": (guard id, blow) he blocks
        self.events = []
        self.seq = 0
        self.hits = 0
        self.log = []
        self.contacts = []
        # The least x of a body's centre: the wall stands behind the player,
        # who starts at the origin facing the guards along +x.
        self.wall_x = None if setup.wall is None else BODY / 2.0 - setup.wall
        bearings = FRONT_BEARINGS if setup.layout == "front" else START_BEARINGS
        if setup.on_places and setup.layout == "places":
            if setup.wall is not None and setup.guards > 1:
                raise ValueError("places round the whole circle lie in the wall")
            bearings = [2.0 * math.pi * k / setup.guards for k in range(setup.guards)]
        dist = HOLD if setup.on_places else setup.start
        self.guards = []
        for gid in range(setup.guards):
            b = bearings[gid]
            g = Guard(
                gid,
                dist * math.cos(b),
                dist * math.sin(b),
                setup.tier,
                gid,
                random.Random(seed * 16 + gid),
            )
            g.facing = wrap(b + math.pi)
            if setup.on_places:
                self.stand_off(g)
            self.guards.append(g)

    # -- helpers --------------------------------------------------------
    def alive(self):
        return [g for g in self.guards if g.state != "down"]

    def dist(self, g):
        return math.hypot(self.px - g.x, self.py - g.y)

    def bearing(self, g):
        """Bearing of the guard from the player."""
        return math.atan2(g.y - self.py, g.x - self.px)

    def pause(self, g):
        if self.s.fixed_pause is not None:
            return self.s.fixed_pause
        return PAUSE_MIN + (PAUSE_MAX - PAUSE_MIN) * g.rng.random()

    def stand_off(self, g):
        g.state = "standoff"
        g.pause_end = self.t + self.pause(g)

    def push(self, time, kind, gid, blow):
        heapq.heappush(self.events, (time, self.seq, kind, gid, blow))
        self.seq += 1

    def anchor(self, alive):
        """The guard who keeps his bearing, and whether he reaches the player
        (the game's fight_places, review of F2): the lowest id of the guards
        in reach; with none in reach, the nearest (of equal ones, up to
        rounding, the lower id)."""
        reach = [g for g in alive if self.dist(g) <= GUARD_REACH + EPS]
        if reach:
            return min(reach, key=lambda g: g.gid), True
        near = min(self.dist(g) for g in alive)
        return (
            min((g for g in alive if self.dist(g) <= near + EPS), key=lambda g: g.gid),
            False,
        )

    def places(self):
        """The bearing of each guard's place, or None for a guard with none,
        who counts as at his place: a lone guard and an anchor in reach,
        who strike from where they stand (design 6.3, review of F2)."""
        alive = self.alive()
        if self.s.layout == "front":
            return {g.gid: FRONT_BEARINGS[g.slot] for g in alive}
        if len(alive) < 2:
            return {g.gid: None for g in alive}
        anchor, in_reach = self.anchor(alive)
        a0 = self.bearing(anchor)
        rest = sorted(
            (g for g in alive if g is not anchor),
            key=lambda g: ((self.bearing(g) - a0) % (2 * math.pi), g.gid),
        )
        step = 2.0 * math.pi / len(alive)
        out = {anchor.gid: None if in_reach else a0}
        taken = [(anchor.x, anchor.y) if in_reach else self.place_point(a0)]
        for k, g in enumerate(rest, start=1):
            place = self.free_place(g, a0 + k * step, taken)
            out[g.gid] = place
            taken.append((g.x, g.y) if place is None else self.place_point(place))
        return out

    def free_place(self, g, bearing, taken):
        """The place on the circle at bearing, or, where it lies behind the
        wall or within a body of a spot given before (taken), the free point
        of the circle nearest to it, of equal ones the one nearer the guard
        (the game's fight_places: the nearest cell he can walk to). With no
        free point, None: he strikes from where he stands."""
        if self.free(self.place_point(bearing), taken):
            return bearing
        qx, qy = self.place_point(bearing)
        # The nearest free point of the circle ends a blocked arc: at the
        # wall, or a body's width from a spot of taken.
        ends = []
        if self.wall_x is not None:
            edge = math.acos(max(-1.0, min(1.0, (self.wall_x - self.px) / HOLD)))
            ends += [edge, -edge]
        for tx, ty in taken:
            r = math.hypot(tx - self.px, ty - self.py)
            if r < EPS:
                continue
            c = (HOLD * HOLD + r * r - BODY * BODY) / (2.0 * HOLD * r)
            if abs(c) <= 1.0:
                t = math.atan2(ty - self.py, tx - self.px)
                ends += [t + math.acos(c), t - math.acos(c)]
        best = None
        for b in ends:
            x, y = self.place_point(b)
            if not self.free((x, y), taken):
                continue
            key = (math.hypot(x - qx, y - qy), math.hypot(x - g.x, y - g.y))
            if best is None or key < best[0]:
                best = (key, b)
        return None if best is None else best[1]

    def free(self, point, taken):
        """Whether a body may stand at point: before the wall and a body's
        width from each spot of taken."""
        x, y = point
        if self.wall_x is not None and x < self.wall_x - EPS:
            return False
        return all(math.hypot(x - tx, y - ty) >= BODY - EPS for tx, ty in taken)

    def round_to(self, place, bearing):
        """How far round the player a guard at bearing walks to place: the
        short way, or with a wall the way in front of the player."""
        if self.wall_x is None:
            return wrap(place - bearing)
        return wrap(place) - bearing

    def keep_off_wall(self, body):
        """Puts a guard who would stand in the wall at its face."""
        if self.wall_x is not None and body.x < self.wall_x:
            body.x = self.wall_x

    def place_point(self, bearing):
        return self.px + HOLD * math.cos(bearing), self.py + HOLD * math.sin(bearing)

    def away_speed(self, g, d):
        """The player's speed away from the guard."""
        return (self.vx * (self.px - g.x) + self.vy * (self.py - g.y)) / max(d, EPS)

    def damage(self, amount, what):
        self.hp -= amount
        self.hits += 1
        self.speed, self.cap = injury(self.hp)
        self.stamina = min(self.stamina, self.cap)
        self.log.append((self.t, what))

    def busy(self, g):
        return g.state in ("windup", "strike")

    # -- the guards' timed states --------------------------------------
    def guard_timers(self):
        t = self.t
        for g in self.alive():
            if g.state == "windup" and t >= g.ws + WINDUP - EPS:
                g.state = "strike"
                if g.parry_from is not None and g.blow > g.parry_from:
                    g.parry_from = None
            if g.state == "strike" and t >= g.contact - EPS:
                self.guard_contact(g)
            elif g.state == "recovery" and t >= g.until - EPS:
                self.stand_off(g)
            elif g.state == "stagger" and t >= g.until - EPS:
                g.state = "approach"

    def block_counts(self, g):
        # A block counts when raised before the strike began; at its exact
        # start it is late (rr_core/src/block.rs, judge_contact: age > strike).
        latest = g.contact if self.s.late_block else g.ws + WINDUP
        if not self.block_up or self.block_since >= latest - EPS:
            return False
        if abs(wrap(self.bearing(g) - self.view)) > BLOCK_ARC + EPS:
            return False
        if self.s.strategy != "block":
            return True
        blow, when = self.answered.get(g.gid, (None, math.inf))
        return blow == g.blow and when < g.ws + WINDUP - EPS

    def guard_contact(self, g):
        to_player = math.atan2(self.py - g.y, self.px - g.x)
        if (
            self.dist(g) <= GUARD_REACH + EPS
            and abs(wrap(to_player - g.facing)) <= STRIKE_ARC + EPS
        ):
            if self.block_counts(g):
                self.no_regen_until = self.t + BLOCK_NO_REGEN
                if self.stamina >= BLOCK_MIN - EPS:
                    self.stamina -= BLOCK_COST
                    self.log.append((self.t, "blocked"))
                else:
                    self.stamina = 0.0
                    self.block_up = False
                    self.want_block = False
                    self.damage(GUARD_DAMAGE * BROKEN_SHARE, "broken")
            else:
                self.damage(GUARD_DAMAGE, "hit")
        else:
            self.log.append((self.t, "missed"))
        g.token = False
        if g.stagger_pending:
            self.stagger(g)
        else:
            g.state = "recovery"
            g.until = self.t + RECOVERY
        self.contacts.append(g)

    def stagger(self, g):
        g.stagger_pending = False
        g.state = "stagger"
        g.until = self.t + STAGGER
        d = max(self.dist(g), EPS)
        k = SLIDE / STAGGER / d
        g.slide = ((g.x - self.px) * k, (g.y - self.py) * k)

    # -- tokens (design 6.3) -------------------------------------------
    def tokens(self):
        alive = self.alive()
        count = 1 if self.s.tokens == "one" or len(alive) <= 2 else 2
        places = self.places()
        while True:
            holders = [g for g in alive if g.token]
            if len(holders) >= count:
                return
            if holders and not all(
                g.state == "strike"
                or (g.state == "windup" and self.t - g.ws >= SECOND_TOKEN_DELAY - EPS)
                for g in holders
            ):
                return
            ready = []
            for g in alive:
                if g.token or g.state != "standoff" or self.t < g.pause_end - EPS:
                    continue
                place = places[g.gid]
                if place is None:
                    ready.append(g)
                    continue
                qx, qy = self.place_point(place)
                if math.hypot(g.x - qx, g.y - qy) <= PLACE_TOLERANCE + EPS:
                    ready.append(g)
            if not ready:
                return
            g = min(ready, key=lambda r: (r.pause_end, r.gid))
            g.token = True
            g.state = "windup"
            g.ws = self.t
            g.contact = self.t + WINDUP + STRIKE
            g.blow += 1
            self.on_windup(g)

    # -- the player ----------------------------------------------------
    def on_windup(self, g):
        s = self.s
        if s.strategy not in ("block", "step", "both"):
            return
        if s.answer_at is not None:
            answer = self.t + s.answer_at
        else:
            mean, spread = SKILLS[s.skill]
            rt = max(RT_FLOOR, normal(self.rt_rng, mean, spread))
            answer = self.t + POSE_SHOWS + rt + INPUT_DELAY
            if abs(wrap(self.bearing(g) - self.view)) > VIEW_HALF:
                answer += TURN_COST
            if answer - self.last_answer < SECOND_TASK_WINDOW:
                answer += s.second_task
        self.last_answer = answer
        self.push(answer, "answer", g.gid, g.blow)
        if s.strategy == "step" and s.cut == "on_contact":
            self.push(
                g.contact - self.contact_of(self.kind_for(g)), "press", g.gid, g.blow
            )

    def kind_for(self, g):
        lone = len(self.alive()) == 1
        if self.s.thrust_on_mail and g.tier == "mail" and lone:
            return "thrust"
        return "slash"

    def contact_of(self, kind):
        return THRUST_CONTACT if kind == "thrust" else self.s.contact

    def player_events(self):
        while self.events and self.events[0][0] <= self.t + EPS:
            _, _, kind, gid, blow = heapq.heappop(self.events)
            g = self.guards[gid]
            if g.state == "down":
                continue
            if kind == "answer" and g.blow == blow and self.busy(g):
                self.view = self.bearing(g)
                self.answered[gid] = (blow, self.t)
                if self.s.strategy == "both" and self.step_or_block(g) == "step":
                    self.dodge[gid] = blow
                elif self.s.strategy in ("block", "both"):
                    self.block_for.add((gid, blow))
                    when = max(self.t, g.ws + BLOCK_INTO_WINDUP)
                    self.push(when, "raise", gid, blow)
            elif kind == "raise" and g.blow == blow and self.busy(g):
                self.want_block = True
            elif kind == "press":
                self.press(g, blow)

    def press(self, g, blow):
        s = self.s
        if s.cut == "on_contact":
            if g.blow != blow or not self.busy(g):
                return
        elif g.state != "recovery":
            return
        if s.strategy == "block" and any(
            self.busy(o) for o in self.alive() if o is not g
        ):
            return
        if s.strategy == "both" and self.blocking(g):
            return  # a cut would drop the block another blow needs
        if self.blow is not None or self.t - self.last_press < BLOW_GATE - EPS:
            return
        if self.stamina < BLOW_COST - EPS:
            return
        kind = self.kind_for(g)
        end = THRUST_END if kind == "thrust" else SLASH_END
        self.stamina -= BLOW_COST
        self.last_press = self.t
        self.view = self.bearing(g)
        self.block_up = False
        self.blow = [g, kind, self.t + self.contact_of(kind), self.t + end, False]

    def step_or_block(self, g):
        """The answer of a player who both steps back and blocks ("both"), to
        the wind-up of g, at the moment he answers: a step back while it can
        still dodge the blow, else the block. The step can dodge when it
        starts no later in the wind-up than latest_step_start for his health
        (design 12: 0.52 s healthy), and when the wall leaves room behind him
        for the step to STEP_TO (at a wall the step is cut short)."""
        if self.t - g.ws > latest_step_start(self.hp) + EPS:
            return "block"
        d = max(self.dist(g), EPS)
        away = (self.px - g.x) / d
        if self.wall_x is not None and away < -EPS:
            room = (self.px - self.wall_x) / -away
            if room < STEP_TO - d - EPS:
                return "block"
        return "step"

    def blocking(self, g):
        """Whether he blocks the blow of a guard other than g who winds up
        or strikes ("both")."""
        return any(
            self.busy(o) and (o.gid, o.blow) in self.block_for
            for o in self.alive()
            if o is not g
        )

    def player_blow(self):
        if self.blow is None:
            return
        g, kind, contact, end, landed = self.blow
        if not landed and self.t >= contact - EPS:
            self.blow[4] = True
            reach = THRUST_REACH if kind == "thrust" else SLASH_REACH
            if (
                g.state in ("strike", "recovery")
                and g.parry_from is None
                and self.dist(g) <= reach + EPS
            ):
                self.wound(
                    g, THRUST_POINTS if kind == "thrust" else SLASH_POINTS[g.tier]
                )
        if self.t >= end - EPS:
            self.blow = None

    def wound(self, g, points):
        g.points += points
        g.parry_from = g.blow
        self.log.append((self.t, f"cut guard {g.gid}"))
        if g.points >= LETHAL_POINTS:
            g.state = "down"
            g.token = False
            self.log.append((self.t, f"guard {g.gid} falls"))
        elif g.state == "recovery":
            self.stagger(g)
        else:
            g.stagger_pending = True

    def after_contacts(self):
        s = self.s
        for g in self.contacts:
            if g.state == "down":
                continue
            if s.strategy == "step" and s.cut == "after":
                self.push(self.t + CUT_AFTER_CONTACT, "press", g.gid, g.blow)
            elif s.strategy == "both":
                self.block_for.discard((g.gid, g.blow))
                if not self.blocking(g):
                    self.block_up = False
                    self.want_block = False
                self.push(self.t + CUT_AFTER_CONTACT, "press", g.gid, g.blow)
            elif s.strategy == "block":
                if not any(self.busy(o) for o in self.alive()):
                    self.block_up = False
                    self.want_block = False
                    self.push(self.t + CUT_AFTER_CONTACT, "press", g.gid, g.blow)
            elif s.strategy == "lead":
                self.block_up = False
                self.want_block = False
        self.contacts = []

    def lead_block(self):
        for g in self.alive():
            if g.state == "standoff":
                left = g.pause_end + WINDUP + STRIKE - self.t
            elif self.busy(g):
                left = g.contact - self.t
            else:
                continue
            if left <= self.s.lead + EPS:
                self.want_block = True

    def raise_block(self):
        if self.s.strategy == "lead":
            self.lead_block()
        if (
            self.want_block
            and not self.block_up
            and self.blow is None
            and self.stamina >= BLOCK_MIN - EPS
        ):
            self.block_up = True
            self.block_since = self.t

    # -- movement ------------------------------------------------------
    def move_player(self):
        want_x = want_y = 0.0
        if self.s.strategy in ("step", "both"):
            sx = sy = 0.0
            for g in self.alive():
                blow, _ = self.answered.get(g.gid, (None, 0.0))
                d = self.dist(g)
                if blow != g.blow or not self.busy(g) or d >= STEP_TO:
                    continue
                if self.s.strategy == "both" and self.dodge.get(g.gid) != g.blow:
                    continue  # he blocks this blow
                closing = max(0.0, self.away_speed(g, d) - FOLLOW)
                if STEP_TO - d <= closing * closing / (2.0 * ACCEL):
                    continue  # brakes to stop at STEP_TO
                sx += (self.px - g.x) / d
                sy += (self.py - g.y) / d
            norm = math.hypot(sx, sy)
            if norm > EPS:
                walk = WALK * self.speed * (BLOCK_WALK if self.block_up else 1.0)
                want_x = sx / norm * walk
                want_y = sy / norm * walk
        dx, dy = want_x - self.vx, want_y - self.vy
        dv = math.hypot(dx, dy)
        if dv > ACCEL * DT:
            dx, dy = dx / dv * ACCEL * DT, dy / dv * ACCEL * DT
        self.vx += dx
        self.vy += dy
        self.px += self.vx * DT
        self.py += self.vy * DT
        for g in self.alive():
            d = self.dist(g)
            if d < BODY:
                nx, ny = (self.px - g.x) / max(d, EPS), (self.py - g.y) / max(d, EPS)
                self.px, self.py = g.x + nx * BODY, g.y + ny * BODY
                inward = self.vx * nx + self.vy * ny
                if inward < 0.0:
                    self.vx -= inward * nx
                    self.vy -= inward * ny
        if self.wall_x is not None and self.px < self.wall_x:
            # He stops at the wall and slides along it.
            self.px = self.wall_x
            self.vx = max(0.0, self.vx)

    def move_guards(self):
        places = self.places()
        for g in self.alive():
            d = max(self.dist(g), EPS)
            ux, uy = (self.px - g.x) / d, (self.py - g.y) / d
            to_player = math.atan2(uy, ux)
            if g.state == "approach":
                speed = RUN
                if d <= FIGHT_START:
                    speed = min(RUN, max(0.0, self.away_speed(g, d)) + FOLLOW)
                if g.points:
                    speed *= WOUNDED_PACE
                step = min(speed * DT, max(0.0, d - HOLD))
                g.x += ux * step
                g.y += uy * step
                g.facing = to_player
                if d - step <= HOLD + 1e-6:
                    self.stand_off(g)
            elif g.state == "standoff" and self.s.hold_first:
                place = places[g.gid]
                if place is None:  # he holds the stand-off where he stands
                    place = self.bearing(g)
                self.hold_then_walk_round(g, d, ux, uy, place)
                g.facing = to_player
            elif g.state == "standoff":
                b = self.bearing(g)
                place = b if places[g.gid] is None else places[g.gid]
                turn = max(-0.5, min(0.5, self.round_to(place, b)))
                ax, ay = self.place_point(b + turn)
                gap = math.hypot(ax - g.x, ay - g.y)
                step = min(RUN * DT, gap)
                if gap > EPS:
                    g.x += (ax - g.x) / gap * step
                    g.y += (ay - g.y) / gap * step
                g.facing = to_player
            elif self.busy(g):
                diff = wrap(to_player - g.facing)
                g.facing = wrap(
                    g.facing + max(-TURN_RATE * DT, min(TURN_RATE * DT, diff))
                )
                if d > HOLD:
                    speed = min(FOLLOW, max(0.0, self.away_speed(g, d)))
                    step = min(speed * DT, d - HOLD)
                    g.x += ux * step
                    g.y += uy * step
            elif g.state == "stagger":
                g.x += g.slide[0] * DT
                g.y += g.slide[1] * DT
        alive = self.alive()
        for i, a in enumerate(alive):
            for b in alive[i + 1 :]:
                d = math.hypot(a.x - b.x, a.y - b.y)
                if d < BODY:
                    nx, ny = (a.x - b.x) / max(d, EPS), (a.y - b.y) / max(d, EPS)
                    half = (BODY - d) / 2.0
                    a.x, a.y = a.x + nx * half, a.y + ny * half
                    b.x, b.y = b.x - nx * half, b.y - ny * half
        for g in alive:
            self.keep_off_wall(g)

    def hold_then_walk_round(self, g, d, ux, uy, place):
        """Stand-off, read as: hold 1.0 m first, walk round with the rest."""
        budget = RUN * DT
        radial = max(-budget, min(budget, d - HOLD))
        if not self.s.give_ground:
            radial = max(0.0, radial)
        rest = math.sqrt(max(0.0, budget * budget - radial * radial))
        side = max(-rest, min(rest, self.round_to(place, self.bearing(g)) * HOLD))
        # (ux, uy) points at the player; (-uy, ux) turns the bearing positive.
        g.x += ux * radial + uy * side
        g.y += uy * radial - ux * side

    def stamina_step(self):
        if self.block_up:
            self.stamina = max(0.0, self.stamina - BLOCK_DRAIN * DT)
        elif self.t >= self.no_regen_until - EPS and self.blow is None:
            self.stamina = min(self.cap, self.stamina + REGEN * self.cap * DT)

    # -- the loop ------------------------------------------------------
    def run(self):
        step = 0
        while True:
            self.t = step * DT
            self.guard_timers()
            if self.hp <= 0.0:
                return Result(False, True, self.hits, self.t, self.log)
            self.player_events()
            self.player_blow()
            if not self.alive():
                return Result(True, False, self.hits, self.t, self.log)
            self.tokens()
            self.after_contacts()
            self.raise_block()
            self.move_player()
            self.move_guards()
            self.stamina_step()
            if self.t >= MAX_TIME:
                return Result(False, False, self.hits, self.t, self.log)
            step += 1


def run(setup, seed):
    """One duel; the same seed gives the same duel."""
    return Duel(setup, seed).run()


def first_blow_hits(answer_at, hp):
    """Whether one guard's first blow hits a player who starts his step back
    answer_at seconds into the wind-up."""
    setup = Setup(
        strategy="step", answer_at=answer_at, hp=hp, on_places=True, fixed_pause=0.6
    )
    log = run(setup, seed=1).log
    return next(w for _, w in log if w in ("hit", "missed")) == "hit"


@functools.cache
def latest_step_start(hp):
    """The latest start of a step back that avoids the blow, s into the wind-up."""
    low, high = 0.0, WINDUP + STRIKE
    while high - low > DT / 4:
        mid = (low + high) / 2
        if first_blow_hits(mid, hp):
            high = mid
        else:
            low = mid
    return low


# -- the duel table (N1, record section 4, second run) ----------------------

SKILL_ORDER = ("skilled", "average", "novice")

# Rows: label, guards, tier, layout, tokens, strategies.
ROWS = (
    ("one, militia", 1, "militia", "places", "n1", ("block", "step")),
    ("one, mail", 1, "mail", "places", "n1", ("block", "step")),
    ("two, militia", 2, "militia", "places", "n1", ("block", "step")),
    ("two, mail", 2, "mail", "places", "n1", ("block", "step")),
    ("three, militia", 3, "militia", "places", "n1", ("block", "step")),
    ("three, mail", 3, "mail", "places", "n1", ("block", "step")),
    (
        "three, militia, one token only",
        3,
        "militia",
        "places",
        "one",
        ("block", "step"),
    ),
    ("three, mail, one token only", 3, "mail", "places", "one", ("block", "step")),
    ("two, militia, every guard in front", 2, "militia", "front", "n1", ("step",)),
    ("three, militia, every guard in front", 3, "militia", "front", "n1", ("step",)),
)

# N1's shares (won %, won without a hit %), skilled, average, novice.
N1 = {
    ("one, militia", "block"): ((100, 100), (100, 100), (100, 83)),
    ("one, militia", "step"): ((100, 100), (100, 100), (78, 54)),
    ("one, mail", "block"): ((100, 100), (100, 100), (100, 83)),
    ("one, mail", "step"): ((100, 100), (100, 100), (77, 54)),
    ("two, militia", "block"): ((0, 0), (0, 0), (0, 0)),
    ("two, militia", "step"): ((75, 70), (12, 3), (1, 0)),
    ("two, mail", "block"): ((0, 0), (0, 0), (0, 0)),
    ("two, mail", "step"): ((67, 65), (2, 0), (0, 0)),
    ("three, militia", "block"): ((0, 0), (0, 0), (0, 0)),
    ("three, militia", "step"): ((0, 0), (0, 0), (0, 0)),
    ("three, mail", "block"): ((0, 0), (0, 0), (0, 0)),
    ("three, mail", "step"): ((0, 0), (0, 0), (0, 0)),
    ("three, militia, one token only", "block"): ((0, 0), (0, 0), (0, 0)),
    ("three, militia, one token only", "step"): ((79, 74), (1, 0), (0, 0)),
    ("three, mail, one token only", "block"): ((0, 0), (0, 0), (0, 0)),
    ("three, mail, one token only", "step"): ((69, 65), (0, 0), (0, 0)),
    ("two, militia, every guard in front", "step"): ((100, 100), (100, 98), (49, 33)),
    ("three, militia, every guard in front", "step"): ((99, 94), (56, 37), (6, 1)),
}

LIMIT = 10  # percentage points (plan v0.11.0, S2)


@dataclasses.dataclass
class Cell:
    won: int
    clean: int  # won without a hit
    dead: int
    duels: int
    dead_time: float  # mean time of death, s (0 when nobody died)

    def share(self, count):
        return round(100.0 * count / self.duels)


STRATEGIES = ("block", "step", "both")


def cell_seed(row, strategy, skill, duel):
    """A fixed seed for each duel of the table, the same for every contact.
    A player who does both ("both") gets the seeds of the step back, so the
    two are paired."""
    strategy = min(strategy, 1)
    return ((row * 2 + strategy) * 3 + skill) * 100_000 + duel


def run_cell(args):
    """One cell of the table; a seventh item of args, when given, is the wall
    (Setup.wall)."""
    row, strategy, skill, contact, duels, hold_first = args[:6]
    wall = args[6] if len(args) > 6 else None
    _, guards, tier, layout, tokens, _ = ROWS[row]
    name = STRATEGIES[strategy]
    setup = Setup(
        guards=guards,
        tier=tier,
        layout=layout,
        tokens=tokens,
        strategy=name,
        skill=SKILL_ORDER[skill],
        contact=contact,
        hold_first=hold_first,
        wall=wall,
    )
    won = clean = dead = 0
    dead_time = 0.0
    for duel in range(duels):
        result = run(setup, cell_seed(row, strategy, skill, duel))
        won += result.won
        clean += result.won and result.hits == 0
        if result.dead:
            dead += 1
            dead_time += result.end
    return (row, name, skill), Cell(won, clean, dead, duels, dead_time / max(dead, 1))


def table(contact, duels=150, jobs=1, hold_first=True):
    """Every cell of the table: {(row, strategy, skill): Cell}."""
    work = [
        (row, ("block", "step").index(name), skill, contact, duels, hold_first)
        for row, spec in enumerate(ROWS)
        for name in spec[5]
        for skill in range(3)
    ]
    if jobs > 1:
        methods = multiprocessing.get_all_start_methods()
        context = multiprocessing.get_context("fork") if "fork" in methods else None
        with ProcessPoolExecutor(max_workers=jobs, mp_context=context) as pool:
            return dict(pool.map(run_cell, work))
    return dict(map(run_cell, work))


# The wall case (design 12, Q79, D15): an average player against one, two and
# three guards in militia, in the open and with his back to a wall; the rows
# of ROWS, so the seeds are those of the table.
WALL_ROWS = (0, 2, 4)
SMALL, LARGE = 150, 600  # duels for a share of 0 % or 100 %, and for any other


def sized_cell(args):
    """A cell of SMALL duels, run again with LARGE when its share won lies
    between 0 % and 100 % (plan v0.11.0, S2). args as for run_cell, without
    the count of duels."""
    row, strategy, skill, contact, hold_first, wall = args
    key, cell = run_cell((row, strategy, skill, contact, SMALL, hold_first, wall))
    if 0 < cell.won < cell.duels:
        key, cell = run_cell((row, strategy, skill, contact, LARGE, hold_first, wall))
    return (key, wall), cell


def wall_table(contact=SLASH_CONTACT, jobs=1, strategies=("step",)):
    """{(row, strategy, skill, wall): Cell} of an average player, in the
    open (wall None) and with his back to a wall (BACK_TO_WALL)."""
    work = [
        (row, STRATEGIES.index(name), 1, contact, True, wall)
        for name in strategies
        for row in WALL_ROWS
        for wall in (None, BACK_TO_WALL)
    ]
    if jobs > 1:
        methods = multiprocessing.get_all_start_methods()
        context = multiprocessing.get_context("fork") if "fork" in methods else None
        with ProcessPoolExecutor(max_workers=jobs, mp_context=context) as pool:
            done = list(pool.map(sized_cell, work))
    else:
        done = list(map(sized_cell, work))
    return {key + (wall,): cell for (key, wall), cell in done}


def wall_markdown(cells):
    """The wall case as Markdown: won %, won without a hit %, duels."""
    lines = [
        "| Guards (militia), average player | Strategy | In the open | Back to a wall |",
        "|---|---|---|---|",
    ]
    for (row, name, skill, wall), cell in cells.items():
        if wall is not None:
            continue
        walled = cells[(row, name, skill, BACK_TO_WALL)]
        texts = [f"{text_cell(c)} ({c.duels} duels)" for c in (cell, walled)]
        lines.append(f"| {ROWS[row][0]} | {name} | {texts[0]} | {texts[1]} |")
    return "\n".join(lines)


def text_cell(cell):
    out = f"{cell.share(cell.won)}/{cell.share(cell.clean)}"
    if cell.dead and cell.won == 0 and cell.dead == cell.duels:
        out += f" (dead at {cell.dead_time:.1f} s)"
    return out


def markdown(cells, compare=False):
    """The table as Markdown: won %, then won without a hit %."""
    head = "| Guards, tier | Blocks: skilled, average, novice | Steps back: skilled, average, novice |"
    lines = [head, "|---|---|---|"]
    off_rows = []
    for row, spec in enumerate(ROWS):
        parts = []
        off = False
        for name in ("block", "step"):
            if name not in spec[5]:
                parts.append("—")
                continue
            texts = []
            for skill in range(3):
                cell = cells[(row, name, skill)]
                text = text_cell(cell)
                if compare:
                    n1_won, n1_clean = N1[(spec[0], name)][skill]
                    d_won = cell.share(cell.won) - n1_won
                    d_clean = cell.share(cell.clean) - n1_clean
                    text += f" [N1 {n1_won}/{n1_clean}, {d_won:+d}/{d_clean:+d}]"
                    off = off or max(abs(d_won), abs(d_clean)) > LIMIT
                texts.append(text)
            parts.append(", ".join(texts))
        if off:
            off_rows.append(spec[0])
        lines.append(f"| {spec[0]} | {parts[0]} | {parts[1]} |")
    if compare:
        lines.append("")
        lines.append(f"Rows off by more than {LIMIT} points: {len(off_rows)}")
        lines.extend(f"- {label}" for label in off_rows)
    return "\n".join(lines)


def figures():
    """The fixed figures of design section 12, as computed by this model."""
    out = []
    for guards in (1, 2, 3):
        setup = Setup(guards=guards, strategy="still", on_places=True, fixed_pause=0.6)
        out.append(
            f"still player, {guards} guard(s): dead at {run(setup, 1).end:.2f} s"
        )
    held = run(Setup(strategy="held", on_places=True, fixed_pause=0.6), 1)
    out.append(f"held block: {[(round(t, 2), w) for t, w in held.log]}")
    for lead in (0.16, 0.30, 0.45, 0.60, 0.75):
        for late in (False, True):
            setup = Setup(
                strategy="lead",
                lead=lead,
                on_places=True,
                fixed_pause=0.6,
                late_block=late,
            )
            result = run(setup, 1)
            out.append(
                f"lead {lead:.2f} s{' (late block counts)' if late else ''}: "
                f"dead at {result.end:.2f} s"
            )
    out.append(f"latest step back, healthy: {latest_step_start(100.0):.3f} s")
    out.append(f"latest step back, wounded: {latest_step_start(50.0):.3f} s")
    for tier, thrust in (("militia", True), ("mail", True), ("mail", False)):
        setup = Setup(
            tier=tier,
            thrust_on_mail=thrust,
            cut="on_contact",
            answer_at=0.32,
            on_places=True,
            fixed_pause=0.6,
        )
        kind = "thrusts" if thrust and tier == "mail" else "slashes"
        out.append(f"skilled player, {tier}, {kind}: won at {run(setup, 1).end:.2f} s")
    return "\n".join(out)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("command", choices=("table", "compare", "figures", "wall"))
    parser.add_argument("--contact", type=float, default=SLASH_CONTACT_N1)
    parser.add_argument("--duels", type=int, default=150)
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument(
        "--walk-round-first",
        action="store_true",
        help="the first reading of the stand-off: walk round before holding 1.0 m",
    )
    args = parser.parse_args(argv)
    if args.command == "figures":
        print(figures())
        return 0
    if args.command == "wall":
        cells = wall_table(args.contact, args.jobs, ("step", "block", "both"))
        print(
            f"Slash contact {args.contact} s, {SMALL} duels for a share of 0 % "
            f"or 100 %, else {LARGE}; the seeds of the table.\n"
        )
        print(wall_markdown(cells))
        return 0
    hold_first = not args.walk_round_first
    cells = table(args.contact, args.duels, args.jobs, hold_first)
    reading = "holds 1.0 m first" if hold_first else "walks round first"
    print(
        f"Slash contact {args.contact} s, {args.duels} duels per cell, "
        f"stand-off {reading}.\n"
    )
    print(markdown(cells, compare=args.command == "compare"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
