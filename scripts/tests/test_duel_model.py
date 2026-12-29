# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of duel_model.py: the fixed figures of the combat design, section 12."""

import contextlib
import dataclasses
import importlib.util
import io
import math
import sys
import unittest
from pathlib import Path
from unittest import mock


def load(name):
    path = Path(__file__).resolve().parent.parent / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module  # so that worker processes can find run_cell
    spec.loader.exec_module(module)
    return module


duel_model = load("duel_model")


class StillPlayer(unittest.TestCase):
    def test_a_still_player_dies_as_the_design_table_says(self):
        for guards, dead in ((1, 3.5), (2, 2.1), (3, 1.65)):
            with self.subTest(guards=guards):
                setup = duel_model.Setup(
                    guards=guards, strategy="still", on_places=True, fixed_pause=0.6
                )
                result = duel_model.run(setup, seed=1)
                self.assertFalse(result.won)
                self.assertAlmostEqual(result.end, dead, delta=0.001)


def events(result, what):
    return [round(t, 3) for t, w in result.log if w == what]


class Blocks(unittest.TestCase):
    def test_a_block_held_all_along_breaks_at_the_third_blow(self):
        setup = duel_model.Setup(strategy="held", on_places=True, fixed_pause=0.6)
        result = duel_model.run(setup, seed=1)
        self.assertEqual(events(result, "blocked"), [1.35, 3.5])
        self.assertEqual(events(result, "broken"), [5.65])
        self.assertEqual(events(result, "hit"), [7.8, 9.95])
        self.assertTrue(result.dead)

    def test_timed_blocks_run_out_by_their_lead(self):
        # Design 12: first hit (or broken block) and death by the lead of the
        # block before each contact.
        for lead, first, dead in (
            (0.16, 14.25, 20.7),
            (0.30, 12.1, 18.55),
            (0.45, 9.95, 16.4),
            (0.60, 7.8, 14.25),
            (0.75, 7.8, 14.25),
        ):
            with self.subTest(lead=lead):
                setup = duel_model.Setup(
                    strategy="lead", lead=lead, on_places=True, fixed_pause=0.6
                )
                result = duel_model.run(setup, seed=1)
                hurt = events(result, "hit") + events(result, "broken")
                self.assertTrue(result.dead)
                self.assertEqual(min(hurt), first)
                self.assertAlmostEqual(result.end, dead, delta=0.001)

    def test_a_block_raised_as_the_strike_begins_is_late(self):
        # rr_core/src/block.rs, judge_contact: a block counts only when its
        # age at contact exceeds the time since the strike began (study S4).
        duel = duel_model.Duel(
            duel_model.Setup(strategy="held", on_places=True, fixed_pause=0.6), 1
        )
        guard = duel.guards[0]
        guard.state, guard.ws = "strike", 0.6
        strike = guard.ws + duel_model.WINDUP
        guard.contact = strike + duel_model.STRIKE
        duel.block_up = True
        for since, counts in ((strike - duel_model.DT, True), (strike, False)):
            with self.subTest(since=since):
                duel.block_since = since
                self.assertEqual(duel.block_counts(guard), counts)

    def test_the_design_s_22_85_s_needs_a_block_that_rises_in_the_strike(self):
        # Design 12 gives 22.85 s for a lead of 0.16 s. By its rule a block
        # raised in the strike is too late, which gives 20.7 s (above); the
        # 22.85 s come back only when such a block counts.
        setup = duel_model.Setup(
            strategy="lead", lead=0.16, on_places=True, fixed_pause=0.6
        )
        late = duel_model.run(dataclasses.replace(setup, late_block=True), seed=1)
        self.assertAlmostEqual(late.end, 22.85, delta=0.001)
        self.assertEqual(events(late, "broken"), [20.7])


class StepBack(unittest.TestCase):
    def test_the_latest_start_of_a_step_back(self):
        self.assertAlmostEqual(duel_model.latest_step_start(100.0), 0.520, delta=0.003)
        self.assertAlmostEqual(duel_model.latest_step_start(50.0), 0.437, delta=0.003)

    def test_a_skilled_player_who_cuts_at_the_guards_contact(self):
        # Design 12: Gerald falls to two cuts at 3.71 s; a guard in mail to two
        # thrusts at 3.71 s or to three slashes at 6.07 s.
        for tier, thrust, end in (
            ("militia", True, 3.71),
            ("mail", True, 3.71),
            ("mail", False, 6.07),
        ):
            with self.subTest(tier=tier, thrust=thrust):
                setup = duel_model.Setup(
                    tier=tier,
                    thrust_on_mail=thrust,
                    cut="on_contact",
                    answer_at=0.32,
                    on_places=True,
                    fixed_pause=0.6,
                )
                result = duel_model.run(setup, seed=1)
                self.assertTrue(result.won)
                self.assertEqual(result.hits, 0)
                self.assertAlmostEqual(result.end, end, delta=0.01)


class StandOff(unittest.TestCase):
    def nearest_while_walking_at_him(self, hold_first, give_ground=True):
        """The player walks at 3.0 m/s at a second guard who walks round."""
        setup = duel_model.Setup(
            guards=2,
            strategy="still",
            fixed_pause=9.0,
            start=1.0,
            hold_first=hold_first,
            give_ground=give_ground,
        )
        duel = duel_model.Duel(setup, 1)
        guard = duel.guards[1]
        nearest = math.inf
        for step in range(300):
            duel.t = step * duel_model.DT
            bearing = duel.bearing(guard)
            duel.vx, duel.vy = 3.0 * math.cos(bearing), 3.0 * math.sin(bearing)
            duel.px += duel.vx * duel_model.DT
            duel.py += duel.vy * duel_model.DT
            duel.move_guards()
            if step > 5:
                nearest = min(nearest, duel.dist(guard))
        return nearest

    def test_a_guard_in_stand_off_holds_a_metre_while_he_walks_round(self):
        self.assertAlmostEqual(
            self.nearest_while_walking_at_him(True), 1.0, delta=0.002
        )
        # The first reading walked round first and let the player close in.
        self.assertLess(self.nearest_while_walking_at_him(False), 0.6)
        # A guard who gives no ground lets him close in too.
        self.assertLess(self.nearest_while_walking_at_him(True, give_ground=False), 0.6)

    def test_a_second_guard_walks_round_to_the_place_opposite_the_first(self):
        duel = duel_model.Duel(
            duel_model.Setup(guards=2, strategy="still", fixed_pause=9.0), 1
        )
        for step in range(1000):
            duel.t = step * duel_model.DT
            duel.move_guards()
        first, second = duel.guards
        self.assertAlmostEqual(duel.dist(first), 1.0, delta=0.001)
        self.assertAlmostEqual(duel.dist(second), 1.0, delta=0.001)
        apart = abs(duel_model.wrap(duel.bearing(second) - duel.bearing(first)))
        self.assertAlmostEqual(apart, math.pi, delta=0.01)


class Anchor(unittest.TestCase):
    """The guard who anchors the places, as the game takes him (review of F2,
    rr_game/src/guards/mod.rs, fight_places): the lowest id of the guards in
    reach; with none in reach, the nearest guard. An anchor in reach has no
    place and strikes from where he stands."""

    def duel_with(self, *spots):
        """Guards at (distance, bearing in degrees) from the player."""
        setup = duel_model.Setup(guards=len(spots), strategy="still")
        duel = duel_model.Duel(setup, 1)
        for guard, (dist, deg) in zip(duel.guards, spots):
            b = math.radians(deg)
            guard.x, guard.y = dist * math.cos(b), dist * math.sin(b)
        return duel

    def test_a_guard_in_reach_anchors_before_a_lower_id_on_his_way(self):
        places = self.duel_with((1.8, 0.0), (1.0, 90.0)).places()
        self.assertIsNone(places[1])
        self.assertAlmostEqual(duel_model.wrap(places[0] + math.pi / 2), 0.0)

    def test_with_none_in_reach_the_nearest_guard_anchors(self):
        places = self.duel_with((1.9, 0.0), (1.6, 90.0), (1.9, 200.0)).places()
        self.assertAlmostEqual(places[1], math.pi / 2)
        self.assertAlmostEqual(
            duel_model.wrap(places[2] - (math.pi / 2 + 2 * math.pi / 3)), 0.0
        )
        self.assertAlmostEqual(
            duel_model.wrap(places[0] - (math.pi / 2 + 4 * math.pi / 3)), 0.0
        )

    def test_guards_at_the_same_distance_give_the_anchor_to_the_lower_id(self):
        # At the start every guard stands 2.0 m away, up to rounding.
        duel = duel_model.Duel(duel_model.Setup(guards=3, strategy="still"), 1)
        places = duel.places()
        self.assertEqual(places[0], duel.bearing(duel.guards[0]))

    def test_a_lone_guard_has_no_place(self):
        self.assertEqual(self.duel_with((1.0, 30.0)).places(), {0: None})


class Watched(duel_model.Duel):
    """A duel that keeps the least x of the player, the guards and their
    places, step by step."""

    def __init__(self, setup, seed):
        super().__init__(setup, seed)
        self.least = {"player": math.inf, "guard": math.inf, "place": math.inf}

    def move_guards(self):
        super().move_guards()
        self.least["player"] = min(self.least["player"], self.px)
        for guard in self.alive():
            self.least["guard"] = min(self.least["guard"], guard.x)
        for bearing in self.places().values():
            if bearing is not None:
                x = self.place_point(bearing)[0]
                self.least["place"] = min(self.least["place"], x)


class Wall(unittest.TestCase):
    """The wall case (design 12, Q79, D15): the player's back against a
    straight wall; no body passes it and no place lies behind it."""

    def walled(self, guards, **changes):
        return duel_model.Setup(guards=guards, wall=duel_model.BACK_TO_WALL, **changes)

    def places(self, setup):
        """The places of three guards in front: the first in reach."""
        duel = duel_model.Duel(setup, 1)
        for guard, (dist, deg) in zip(duel.guards, ((1.0, 0.0), (1.8, 20), (1.8, -20))):
            b = math.radians(deg)
            guard.x, guard.y = dist * math.cos(b), dist * math.sin(b)
        return duel, duel.places()

    def test_the_places_behind_the_player_move_to_his_sides(self):
        duel, places = self.places(self.walled(3, strategy="still"))
        self.assertIsNone(places[0])
        self.assertEqual([round(math.degrees(places[g])) for g in (1, 2)], [90, -90])
        for bearing in (places[1], places[2]):
            self.assertGreaterEqual(duel.place_point(bearing)[0], -1e-9)
        # In the open they lie a third of a circle round, behind him.
        _, places = self.places(duel_model.Setup(guards=3, strategy="still"))
        self.assertEqual(
            [round(math.degrees(duel_model.wrap(places[g]))) for g in (1, 2)],
            [120, -120],
        )

    def test_a_place_keeps_a_body_s_width_from_the_spots_given_before(self):
        duel = duel_model.Duel(self.walled(3, strategy="still"), 1)
        for guard, (dist, deg) in zip(duel.guards, ((1.0, 60), (1.8, 80), (1.8, 0))):
            b = math.radians(deg)
            guard.x, guard.y = dist * math.cos(b), dist * math.sin(b)
        places = duel.places()
        self.assertIsNone(places[0])
        # The place opposite lies in the wall; the side next to the anchor
        # lies within his body, so it goes to the far side.
        self.assertAlmostEqual(math.degrees(places[1]), -90.0)
        # The third place, at -60 degrees, would touch that one: it moves
        # round to a body's width from it.
        (ax, ay), (bx, by) = (duel.place_point(places[g]) for g in (1, 2))
        self.assertAlmostEqual(math.hypot(ax - bx, ay - by), duel_model.BODY)
        self.assertAlmostEqual(math.degrees(places[2]), -55.1, delta=0.1)

    def test_no_body_and_no_place_lies_behind_the_wall_in_a_fight(self):
        for guards in (1, 2, 3):
            for seed in (1, 2, 3):
                with self.subTest(guards=guards, seed=seed):
                    duel = Watched(self.walled(guards), seed)
                    duel.run()
                    for what, least in duel.least.items():
                        if guards == 1 and what == "place":
                            continue  # a lone guard has no place
                        self.assertGreaterEqual(least, duel.wall_x - 1e-9, what)

    def test_a_step_back_stops_at_the_wall(self):
        # The step back of design 12 that avoids the first blow in the open
        # stops at the wall, and the blow hits.
        for wall, hit in ((None, False), (duel_model.BACK_TO_WALL, True)):
            with self.subTest(wall=wall):
                setup = duel_model.Setup(
                    answer_at=0.3, on_places=True, fixed_pause=0.6, wall=wall
                )
                duel = Watched(setup, 1)
                log = duel.run().log
                first = next(w for _, w in log if w in ("hit", "missed"))
                self.assertEqual(first == "hit", hit)
                if wall is None:
                    self.assertLess(duel.least["player"], -0.25)
                else:
                    self.assertEqual(duel.least["player"], duel.wall_x)

    def test_places_round_the_whole_circle_are_refused_at_a_wall(self):
        with self.assertRaises(ValueError):
            duel_model.Duel(self.walled(2, on_places=True), 1)

    @classmethod
    def shares(cls):
        """The wall case of the record, once for the class: slash contact
        0.195 s, the seeds of the table; 150 duels for a share of 0 % or
        100 %, else 600 (design 12, Q79, D15)."""
        if not hasattr(cls, "_cells"):
            cls._cells = duel_model.wall_table(
                duel_model.SLASH_CONTACT, jobs=4, strategies=("step", "both")
            )
        return cls._cells

    def check_shares(self, strategy, exact, between):
        """(won, won without a hit, dead, duels) by (row, wall): exact for
        the cells at 0 % or 100 %; for those between, (won, clean) within a
        few duels of 600, as the last bit of a sum may differ."""
        got = {
            (row, wall): (c.won, c.clean, c.dead, c.duels)
            for (row, name, _, wall), c in self.shares().items()
            if name == strategy
        }
        for key, (won, clean) in between.items():
            with self.subTest(cell=key):
                w, c, dead, duels = got.pop(key)
                self.assertEqual((duels, w + dead), (600, 600))
                self.assertAlmostEqual(w, won, delta=3)
                self.assertAlmostEqual(c, clean, delta=3)
        self.assertEqual(got, exact)

    def test_an_average_player_who_steps_back_in_the_open_and_at_a_wall(self):
        wall = duel_model.BACK_TO_WALL
        self.check_shares(
            "step",
            {
                (0, None): (150, 150, 0, 150),
                (0, wall): (0, 0, 150, 150),
                (2, wall): (0, 0, 150, 150),
                (4, None): (0, 0, 150, 150),
                (4, wall): (0, 0, 150, 150),
            },
            {(2, None): (71, 31)},  # 12 % (5 %)
        )

    def test_an_average_player_who_steps_back_or_blocks(self):
        # He steps back while the step can still dodge the blow, else blocks;
        # at the wall the step is cut short, so he blocks.
        wall = duel_model.BACK_TO_WALL
        self.check_shares(
            "both",
            {
                (0, None): (150, 150, 0, 150),
                (0, wall): (150, 150, 0, 150),
                (4, wall): (0, 0, 150, 150),
            },
            {
                (2, None): (235, 171),  # 39 % (28 %)
                (2, wall): (121, 6),  # 20 % (1 %)
                (4, None): (3, 2),  # 0.5 % (0.3 %)
            },
        )
        # Three guards beat him (design 12): he wins under 50 %, at a wall too.
        for wall in (None, duel_model.BACK_TO_WALL):
            cell = self.shares()[(4, "both", 1, wall)]
            self.assertLess(cell.won / cell.duels, 0.5)

    def test_a_player_who_does_both_steps_back_while_the_step_can_dodge(self):
        # An answer up to latest_step_start into the wind-up (0.52 s healthy)
        # steps back; a later one blocks; at a wall, from a guard in front,
        # he blocks, from a guard at his side he steps along the wall.
        latest = duel_model.latest_step_start(duel_model.MAX_HP)
        for wall, deg, into, answer in (
            (None, 0, latest - 0.01, "step"),
            (None, 0, latest + 0.01, "block"),
            (duel_model.BACK_TO_WALL, 0, 0.3, "block"),
            (duel_model.BACK_TO_WALL, 90, 0.3, "step"),
        ):
            with self.subTest(wall=wall, deg=deg, into=into):
                setup = duel_model.Setup(strategy="both", wall=wall)
                duel = duel_model.Duel(setup, 1)
                guard = duel.guards[0]
                b = math.radians(deg)
                guard.x, guard.y = math.cos(b), math.sin(b)
                guard.state, guard.ws, duel.t = "windup", 1.0, 1.0 + into
                self.assertEqual(duel.step_or_block(guard), answer)

    def test_the_command_prints_the_wall_case(self):
        out = io.StringIO()
        with (
            mock.patch.object(duel_model, "SMALL", 2),
            mock.patch.object(duel_model, "LARGE", 3),
            contextlib.redirect_stdout(out),
        ):
            self.assertEqual(duel_model.main(["wall"]), 0)
        text = out.getvalue()
        self.assertIn("2 duels for a share of 0 % or 100 %, else 3", text)
        for label in ("one", "two", "three"):
            for name in ("step", "block", "both"):
                self.assertIn(f"| {label}, militia | {name} | ", text)


class Table(unittest.TestCase):
    def test_the_same_seed_gives_the_same_duel(self):
        setup = duel_model.Setup(guards=2, skill="novice")
        one, two = duel_model.run(setup, 7), duel_model.run(setup, 7)
        self.assertEqual((one.won, one.hits, one.end), (two.won, two.hits, two.end))
        self.assertEqual(one.log, two.log)

    def test_a_skilled_player_beats_one_guard_without_a_hit(self):
        key, cell = duel_model.run_cell((0, 1, 0, duel_model.SLASH_CONTACT, 5, True))
        self.assertEqual(key, (0, "step", 0))
        self.assertEqual((cell.won, cell.clean, cell.dead), (5, 5, 0))

    def test_a_row_off_by_more_than_ten_points_is_named(self):
        cells = {}
        for row, spec in enumerate(duel_model.ROWS):
            for name in spec[5]:
                for skill in range(3):
                    won, clean = duel_model.N1[(spec[0], name)][skill]
                    cells[(row, name, skill)] = duel_model.Cell(won, clean, 0, 100, 0.0)
        cells[(2, "step", 0)] = duel_model.Cell(86, 70, 0, 100, 0.0)  # +11 points
        cells[(3, "step", 0)] = duel_model.Cell(77, 65, 0, 100, 0.0)  # +10 points
        text = duel_model.markdown(cells, compare=True)
        self.assertIn("Rows off by more than 10 points: 1\n- two, militia", text)
        self.assertNotIn("- two, mail", text)


class Contact(unittest.TestCase):
    def test_the_earlier_contact_lands_the_first_cut_eleven_steps_sooner(self):
        landed = []
        for contact in (duel_model.SLASH_CONTACT_N1, duel_model.SLASH_CONTACT):
            setup = duel_model.Setup(
                contact=contact, answer_at=0.32, on_places=True, fixed_pause=0.6
            )
            log = duel_model.run(setup, seed=1).log
            landed.append(next(t for t, w in log if w == "cut guard 0"))
        # Pressed 0.2 s after the contact at 1.35 s; judged on the 2 ms steps.
        self.assertAlmostEqual(landed[0], 1.768, delta=1e-6)
        self.assertEqual(round((landed[0] - landed[1]) / duel_model.DT), 11)


class Strategies(unittest.TestCase):
    def test_a_skilled_player_who_blocks_beats_one_guard_without_a_hit(self):
        key, cell = duel_model.run_cell((0, 0, 0, duel_model.SLASH_CONTACT, 3, True))
        self.assertEqual(key, (0, "block", 0))
        self.assertEqual((cell.won, cell.clean, cell.dead), (3, 3, 0))

    def test_every_blocker_dies_against_three_guards(self):
        key, cell = duel_model.run_cell((4, 0, 0, duel_model.SLASH_CONTACT, 2, True))
        self.assertEqual(key, (4, "block", 0))
        self.assertEqual((cell.won, cell.dead), (0, 2))
        self.assertEqual(duel_model.text_cell(cell)[:9], "0/0 (dead")

    def test_the_command_prints_the_whole_table(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = duel_model.main(["table", "--duels", "1"])
        self.assertEqual(code, 0)
        text = out.getvalue()
        self.assertIn("1 duels per cell, stand-off holds 1.0 m first", text)
        for label, *_ in duel_model.ROWS:
            self.assertIn(f"| {label} |", text)
        self.assertNotIn("[N1", text)


class Rules(unittest.TestCase):
    def test_a_wound_in_the_strike_staggers_the_guard_after_his_contact(self):
        setup = duel_model.Setup(strategy="still", on_places=True, fixed_pause=0.6)
        duel = duel_model.Duel(setup, 1)
        guard = duel.guards[0]
        for step in range(700):  # the strike begins at 0.6 + 0.6 = 1.2 s
            duel.t = step * duel_model.DT
            duel.guard_timers()
            duel.tokens()
            if guard.state == "strike":
                break
        duel.wound(guard, 3)
        self.assertEqual((guard.state, guard.stagger_pending), ("strike", True))
        duel.t = guard.contact
        duel.guard_timers()
        self.assertEqual(guard.state, "stagger")
        self.assertEqual(events(duel, "hit"), [1.35])

    def test_guards_in_front_keep_their_bearings(self):
        setup = duel_model.Setup(guards=3, layout="front", strategy="still")
        duel = duel_model.Duel(setup, 1)
        self.assertEqual(
            [round(math.degrees(b)) for b in duel.places().values()], [0, 35, -35]
        )

    def test_a_duel_that_never_ends_stops_at_40_s(self):
        setup = duel_model.Setup(strategy="still", fixed_pause=99.0)
        result = duel_model.run(setup, 1)
        self.assertEqual((result.won, result.dead), (False, False))
        self.assertAlmostEqual(result.end, duel_model.MAX_TIME, delta=1e-6)

    def test_the_table_runs_in_worker_processes(self):
        cells = duel_model.table(duel_model.SLASH_CONTACT, duels=1, jobs=2)
        self.assertEqual(len(cells), 54)

    def test_the_command_prints_the_fixed_figures(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(duel_model.main(["figures"]), 0)
        text = out.getvalue()
        self.assertIn("lead 0.16 s: dead at 20.70 s", text)
        self.assertIn("lead 0.16 s (late block counts): dead at 22.85 s", text)
        self.assertIn("latest step back, healthy: 0.520 s", text)


class PlayerEvents(unittest.TestCase):
    def duel(self, **changes):
        setup = duel_model.Setup(on_places=True, fixed_pause=0.6, **changes)
        return duel_model.Duel(setup, 1)

    def test_an_answer_to_a_fallen_guard_is_dropped(self):
        duel = self.duel()
        guard = duel.guards[0]
        guard.state = "down"
        duel.push(0.0, "answer", guard.gid, guard.blow)
        duel.player_events()
        self.assertEqual((duel.answered, duel.events), ({}, []))

    def test_a_planned_cut_needs_the_guard_in_his_recovery(self):
        duel = self.duel()
        guard = duel.guards[0]
        duel.press(guard, guard.blow)  # he is in his stand-off
        self.assertIsNone(duel.blow)
        guard.state = "recovery"
        duel.press(guard, guard.blow)
        self.assertEqual(duel.blow[:2], [guard, "slash"])

    def test_a_cut_timed_to_a_blow_that_is_over_is_dropped(self):
        duel = self.duel(cut="on_contact")
        guard = duel.guards[0]
        guard.state, guard.blow = "strike", 2
        duel.press(guard, 1)
        self.assertIsNone(duel.blow)
        duel.press(guard, 2)
        self.assertEqual(duel.blow[0], guard)

    def test_no_cut_is_planned_on_a_guard_who_fell_at_his_contact(self):
        duel = self.duel()
        guard = duel.guards[0]
        guard.state = "down"
        duel.contacts = [guard]
        duel.after_contacts()
        self.assertEqual((duel.events, duel.contacts), ([], []))


class RulesOfTheGame(unittest.TestCase):
    """The model's game rules use the constants of the game's sources. Every
    constant of the model that the game holds is read here, so none is
    pending (plan v0.11.0, S2 and F5). The model's own readings have no
    source: the time step, the longest duel, the start bearings, the step
    back to 1.3 m and the player's answers of N1 (reaction times and delays,
    the view, the cut 0.2 s after contact, the block 0.35 s into the
    wind-up)."""

    ROOT = Path(__file__).resolve().parents[2]
    CORE = ROOT / "crates/rr_core/src"
    GAME = ROOT / "crates/rr_game/src"
    SOURCE = CORE / "ai/fight.rs"
    OPENINGS = CORE / "ai/fight/openings.rs"
    BLOCK = CORE / "block.rs"
    AI = CORE / "ai/mod.rs"
    BODY = CORE / "body.rs"
    HEALTH = CORE / "health.rs"
    ARC = CORE / "arc.rs"
    BLOW = GAME / "viewmodel/blow.rs"
    EQUIPMENT = GAME / "equipment.rs"
    MOTOR = GAME / "player/motor.rs"

    def text(self, name, source):
        """The right-hand side of the constant name in source, public or not."""
        for line in source.read_text(encoding="utf-8").splitlines():
            for head in (f"pub const {name}:", f"const {name}:"):
                if line.startswith(head):
                    return line.split("=", 1)[1].strip().rstrip(";")
        self.fail(f"no constant {name} in {source.name}")

    def constant(self, name, source=SOURCE):
        return float(self.text(name, source).replace("_", ""))

    def default(self, field, kind, source):
        """The number that impl Default for kind in source gives field."""
        lines = source.read_text(encoding="utf-8").splitlines()
        start = lines.index(f"impl Default for {kind} {{")
        for line in lines[start:]:
            if line.strip().startswith(f"{field}:"):
                return float(line.split(":", 1)[1].strip().rstrip(","))
        self.fail(f"no field {field} in the default {kind}")

    def arms(self, function, source):
        """The numbers of the match arms of fn function in source."""
        lines = source.read_text(encoding="utf-8").splitlines()
        start = next(i for i, line in enumerate(lines) if f"fn {function}(" in line)
        out = {}
        for line in lines[start + 1 :]:
            if line == "    }":
                return out
            if "=>" in line:
                arm, value = line.split("=>")
                out[arm.strip().removeprefix("Self::")] = float(value.strip(" ,"))
        self.fail(f"fn {function} does not end")

    def test_the_blow_times_match_the_game(self):
        for game, model in (
            ("WIND_UP", duel_model.WINDUP),
            ("STRIKE", duel_model.STRIKE),
            ("RECOVERY", duel_model.RECOVERY),
            ("STAGGER", duel_model.STAGGER),
            ("PAUSE_MIN", duel_model.PAUSE_MIN),
            ("PAUSE_MAX", duel_model.PAUSE_MAX),
        ):
            with self.subTest(game=game):
                self.assertEqual(self.constant(game) / 1_000_000, model)

    def test_the_fight_range_arc_and_sword_damage_match_the_game(self):
        self.assertEqual(self.constant("FIGHT_RANGE"), duel_model.FIGHT_START)
        self.assertAlmostEqual(
            math.radians(self.constant("STRIKE_HALF_ARC_DEG")), duel_model.STRIKE_ARC
        )
        self.assertEqual(self.constant("SWORD_DAMAGE"), duel_model.GUARD_DAMAGE)

    def test_the_turn_in_the_wind_up_and_strike_matches_the_game(self):
        self.assertEqual(self.constant("FIGHT_TURN_RATE"), duel_model.TURN_RATE)

    def test_the_second_token_and_the_places_match_the_game(self):
        self.assertEqual(
            self.constant("SECOND_TOKEN_LAG") / 1_000_000, duel_model.SECOND_TOKEN_DELAY
        )
        self.assertEqual(self.constant("SECOND_TOKEN_FROM"), 3)
        self.assertEqual(self.constant("PLACE_RADIUS"), duel_model.HOLD)
        self.assertEqual(self.constant("PLACE_TOLERANCE"), duel_model.PLACE_TOLERANCE)

    def test_the_stagger_slide_matches_the_game(self):
        slide = self.constant("STAGGER_SLIDE", self.OPENINGS)
        self.assertEqual(slide, duel_model.SLIDE)
        # The model has no flinch; the game's is the length of a stagger.
        self.assertEqual(self.constant("FLINCH", self.OPENINGS) / 1_000_000, 0.25)

    def test_the_block_and_the_sword_stamina_match_the_game(self):
        # Combat design 4.5 and 7, as rr_core/src/block.rs holds them (F5).
        for game, model in (
            ("SWORD_BLOW_COST", duel_model.BLOW_COST),
            ("BLOCK_COST", duel_model.BLOCK_COST),
            ("BLOCK_MIN", duel_model.BLOCK_MIN),
            ("BLOCK_DRAIN", duel_model.BLOCK_DRAIN),
            ("BROKEN_SHARE", duel_model.BROKEN_SHARE),
            ("BLOCK_WALK", duel_model.BLOCK_WALK),
        ):
            with self.subTest(game=game):
                self.assertEqual(self.constant(game, self.BLOCK), model)
        no_regen = self.constant("BLOCK_NO_REGEN", self.BLOCK) / 1_000_000
        self.assertEqual(no_regen, duel_model.BLOCK_NO_REGEN)
        self.assertAlmostEqual(
            math.radians(self.constant("BLOCK_HALF_ARC_DEG", self.BLOCK)),
            duel_model.BLOCK_ARC,
        )

    def test_the_bodies_and_the_guard_s_reach_match_the_game(self):
        self.assertEqual(self.constant("GUARD_STAND_OFF", self.BODY), duel_model.HOLD)
        self.assertEqual(
            self.constant("CATCH_REACH", self.BODY), duel_model.GUARD_REACH
        )
        self.assertEqual(self.text("BODY_CONTACT", self.BODY), "2.0 * BODY_RADIUS")
        self.assertEqual(2.0 * self.constant("BODY_RADIUS", self.BODY), duel_model.BODY)

    def test_the_guards_speeds_and_wounds_match_the_game(self):
        run = self.default("run_speed", "GuardParams", self.AI)
        walk = self.default("walk_speed", "GuardParams", self.AI)
        # He runs in the approach and the stand-off, walks in the wind-up
        # and the strike (ai/fight.rs).
        self.assertEqual((run, walk), (duel_model.RUN, duel_model.FOLLOW))
        self.assertEqual(
            self.constant("WOUNDED_PACE", self.AI), duel_model.WOUNDED_PACE
        )
        self.assertEqual(
            self.constant("LETHAL_POINTS", self.AI), duel_model.LETHAL_POINTS
        )
        self.assertEqual(
            {
                "militia": self.constant("SLASH_POINTS", self.AI),
                "mail": self.constant("MAIL_SLASH_POINTS", self.AI),
            },
            duel_model.SLASH_POINTS,
        )
        self.assertEqual(
            self.constant("THRUST_POINTS", self.AI), duel_model.THRUST_POINTS
        )

    def test_the_player_s_sword_matches_the_game(self):
        wind_up = self.constant("SLASH_WIND_UP", self.BLOW)
        arc = self.constant("SLASH_ARC", self.BLOW)
        # The slash meets the target at a share of its arc (Q75: 0.195 s).
        contact = wind_up + self.constant("SLASH_CONTACT", self.BLOW) * arc
        self.assertAlmostEqual(contact, duel_model.SLASH_CONTACT)
        recover = self.constant("SLASH_RECOVER", self.BLOW)
        self.assertAlmostEqual(wind_up + arc + recover, duel_model.SLASH_END)
        # A thrust is held, pulled back and lunged; it meets at the lunge's end.
        lunge = sum(
            self.constant(name, self.BLOW)
            for name in ("THRUST_HOLD", "THRUST_PULL", "THRUST_LUNGE")
        )
        self.assertAlmostEqual(lunge, duel_model.THRUST_CONTACT)
        back = lunge + self.constant("THRUST_RECOVER", self.BLOW)
        self.assertAlmostEqual(back, duel_model.THRUST_END)
        self.assertEqual(self.constant("SLASH_REACH", self.ARC), duel_model.SLASH_REACH)
        self.assertEqual(
            self.constant("THRUST_REACH", self.ARC), duel_model.THRUST_REACH
        )
        self.assertEqual(
            self.constant("SWING_TIME", self.EQUIPMENT), duel_model.BLOW_GATE
        )

    def test_the_player_s_body_matches_the_game(self):
        self.assertEqual(
            self.constant("DEFAULT_MAX_HP", self.HEALTH), duel_model.MAX_HP
        )
        self.assertEqual(
            self.constant("STAMINA_REGEN_PER_SEC", self.HEALTH), duel_model.REGEN
        )
        self.assertEqual(
            self.default("walk_speed", "MoveParams", self.MOTOR), duel_model.WALK
        )
        self.assertEqual(
            self.default("ground_accel", "MoveParams", self.MOTOR), duel_model.ACCEL
        )
        speed = self.arms("speed_multiplier", self.HEALTH)
        cap = self.arms("stamina_cap", self.HEALTH)
        self.assertEqual((speed["Healthy"], cap["Healthy"]), (1.0, 1.0))
        game = tuple(
            (self.constant(below, self.HEALTH), speed[level], cap[level])
            for below, level in (
                ("SEVERE_BELOW", "SeverelyWounded"),
                ("WOUNDED_BELOW", "Wounded"),
                ("BRUISED_BELOW", "Bruised"),
            )
        )
        self.assertEqual(game, duel_model.INJURY)

    def test_a_missing_constant_fails_the_reader(self):
        with self.assertRaises(AssertionError):
            self.constant("NO_SUCH_CONSTANT", self.BLOCK)
        with self.assertRaises(AssertionError):
            self.default("no_such_field", "MoveParams", self.MOTOR)


if __name__ == "__main__":
    unittest.main()
