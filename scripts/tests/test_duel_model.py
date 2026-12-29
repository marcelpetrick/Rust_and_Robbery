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
    """The model's guard blow uses the constants of the game's fight rules."""

    SOURCE = Path(__file__).resolve().parents[2] / "crates/rr_core/src/ai/fight.rs"
    OPENINGS = SOURCE.with_name("fight") / "openings.rs"

    def constant(self, name, source=SOURCE):
        for line in source.read_text(encoding="utf-8").splitlines():
            if line.startswith(f"pub const {name}:"):
                value = line.split("=", 1)[1].strip().rstrip(";").replace("_", "")
                return float(value)
        self.fail(f"no constant {name} in {source.name}")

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


if __name__ == "__main__":
    unittest.main()
