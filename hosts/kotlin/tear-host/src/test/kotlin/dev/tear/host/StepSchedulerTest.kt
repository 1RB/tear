package dev.tear.host

import dev.tear.host.schedule.ReplayDecision
import dev.tear.host.schedule.Schedule
import dev.tear.host.schedule.ScheduleKind
import dev.tear.host.schedule.StepScheduler
import dev.tear.host.schedule.Task
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The step scheduler's draws, pinned against the same seeds and vectors as
 * `crates/tear-protocol/src/step.rs` (`matches_the_typescript_scheduler_draws`),
 * `hosts/typescript/test/schedule.test.ts` and `StepSchedulerTests.swift`.
 */
class StepSchedulerTest {

    private fun tasks(vararg ids: String): List<Task> = ids.map { Task(id = it) }

    private fun drive(scheduler: StepScheduler, schedule: Schedule?, ts: List<Task>, points: Int): String {
        scheduler.begin(schedule)
        return (0 until points).joinToString(",") { ts[scheduler.pick(ts)].id }
    }

    private fun strategy(kind: ScheduleKind, seed: ULong, depth: Int? = null, points: Int? = null) =
        Schedule.Strategy(strategy = kind, seed = seed, depth = depth, points = points)

    @Test
    fun aLaterRequestOfTheSameStepContinuesItsStrategyAndANewStepStartsOver() {
        val schedule = Schedule.Strategy(
            strategy = ScheduleKind.PCT,
            seed = 6uL,
            depth = 2,
            points = 2,
        )
        val scheduler = StepScheduler()
        scheduler.begin(schedule)
        assertEquals("3", tasks("1", "2", "3").let { it[scheduler.pick(it)].id })
        // The step's next request: point 1 is not the change point (0), so the default order
        // runs. The engine's `points` estimate may have grown; the same step keeps its change
        // points and PRNG.
        scheduler.begin(
            Schedule.Strategy(strategy = ScheduleKind.PCT, seed = 6uL, depth = 2, points = 8),
            continuation = true,
        )
        assertEquals("2", tasks("2", "3").let { it[scheduler.pick(it)].id })
        // A new step draws change point 0 again and runs the third task.
        scheduler.begin(schedule)
        assertEquals("3", tasks("1", "2", "3").let { it[scheduler.pick(it)].id })
    }

    @Test
    fun aReplaysTurnKeepsTheActsDemotionsAndANewStepDoesNot() {
        val scheduler = StepScheduler()
        scheduler.begin(
            Schedule.Replay(
                listOf(ReplayDecision(at = 0, pick = 1)),
            ),
        )
        assertEquals("2", tasks("1", "2").let { it[scheduler.pick(it)].id })
        scheduler.begin(Schedule.Replay(emptyList()), continuation = true)
        assertEquals("3", tasks("1", "3").let { it[scheduler.pick(it)].id })
        scheduler.begin(Schedule.Replay(emptyList()))
        assertEquals("1", tasks("1", "3").let { it[scheduler.pick(it)].id })
    }

    @Test
    fun drawsTheSameDecisionsAsRustAndTypeScript() {
        val random = drive(
            StepScheduler(),
            strategy(ScheduleKind.RANDOM, 42uL),
            tasks("1", "2", "3"),
            10,
        )
        val pct = drive(
            StepScheduler(),
            strategy(ScheduleKind.PCT, ULong.MAX_VALUE, depth = 3, points = 6),
            tasks("1", "2", "3"),
            10,
        )
        assertEquals("3311311212", random.replace(",", ""))
        assertEquals("1133333333", pct.replace(",", ""))

        // Mixed and leading-zero ids: the same order and draws as tear-protocol, @tear/host and
        // TearHost, so one implementation drifting changes its picks.
        val mixed = tasks("1a", "2", "10", "00", "0")
        assertEquals(
            listOf("0", "00", "2", "10", "1a"),
            StepScheduler().order(mixed).map { it.id },
        )
        assertEquals(
            "1a,2,0,10,0,10,10,2,1a,2",
            drive(StepScheduler(), strategy(ScheduleKind.RANDOM, 42uL), mixed, 10),
        )
        assertEquals(
            "0,0,2,1a,2,2,2,2,2,2",
            drive(StepScheduler(), strategy(ScheduleKind.PCT, ULong.MAX_VALUE, depth = 3, points = 6), mixed, 10),
        )
    }
}
