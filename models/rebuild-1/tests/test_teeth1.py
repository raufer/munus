# SPDX-License-Identifier: Apache-2.0
"""Teeth, stage 1: one deliberate mutation for each property, and the checker catches it."""
from dataclasses import replace

from kernel import Cfg, scenarios as S, step
from kernel.explore import Scenario
from kernel.props import check
from kernel.worlds import run, take, world

from helpers import caught


def mut(*names, **kw):
    return Cfg(mutate=frozenset(names), **kw)


def test_p1_a_take_that_ignores_capacity():
    caught(S.c1_claims(True, mut("no_room")), "P1")


def test_p7_an_id_that_is_not_looked_up():
    s = world(mut("no_id_lookup"))
    caught(Scenario("P7", s, {"p1": [take("p1", "edit", "/a", id="x")] * 2}), "P7")


def test_p8_a_lapse_recorded_before_its_time():
    s = run(world(mut("lapse_early")), take("p1", "edit", "/a"))
    msg, _ = caught(Scenario("P8 early", s, {}), "P8")
    assert "was recorded at" in msg


def test_p8_a_clock_that_runs_back():
    s = world(mut("time_back"))
    msg, _ = caught(Scenario("P8 clock", s, {}, free=lambda s: [("tick", 1)], budget={"tick": 1}), "P8")
    assert "time ran back" in msg


def test_p10_a_token_that_is_the_holds_own_generation():
    caught(S.c3(False), "P10")


def test_p14_any_principal_may_take_a_seat():
    caught(S.c7(False), "P14")


def test_chain_a_link_that_does_not_match():
    s = world(mut("break_chain"))
    assert [n for n, _ in check(s, ("x",), s)] == ["CHAIN"]


def test_ack_an_ok_given_before_the_entry_is_durable():
    s = world()
    t = s.clone()
    t.cfg = replace(s.cfg, async_durable=True, mutate=frozenset({"ack_early"}))
    t = step(t, take("p1", "edit", "/a"))
    u = step(t, ("failover",))
    assert [n for n, _ in check(t, ("failover",), u)] == ["ACK"]
