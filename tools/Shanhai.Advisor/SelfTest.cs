namespace Shanhai.Advisor;

internal static class SelfTest
{
    public static int Run()
    {
        var attack = new Card("a", "挥爪", 1, "enemy", 1, [new("damage", 8)], false, true, true);
        var guard = new Card("g", "盘尾", 1, "own", 2, [new("shield", 9)], false, true, true);
        var charge = new Card("c", "吐纳", 0, "own", 3, [new("energy", 2)], true, true, true);
        var sample = new Snapshot(1, "duel", "Player", 1, false, true, 1, 7, 60, 0,
            new(), new(), 10, 100, 0, 16, 3, [12], "掠火扑击", [[new("damage", 12)]],
            [attack, guard], null, [], [], 0);

        Check(sample, "出「盘尾」");
        Check(sample with { EnemyHp = 24 }, "出「挥爪」");
        Check(sample with { EnemyHp = 24, EnemyShield = 1 }, "出「盘尾」");
        var heavy = attack with { Name = "顶撞", Cost = 2, Ready = false };
        var funded = sample with { Hand = [heavy, charge], EnemyHp = 24, Energy = 0 };
        Check(funded, "出「吐纳」");
        if (Advisor.Recommend(funded).Sequence != "吐纳 → 顶撞") throw new InvalidOperationException("Energy route");
        Check(sample with { Hand = [guard], Recipes = [new("回锋", ["a", "g"], [new("damage", 50)])],
            Combo = ["a"], ComboMs = 400 }, "出「盘尾」", "回锋");
        Check(sample with { Phase = "Finished", Busy = true }, "战斗已结束");
        Check(sample with { Mode = "tutorial", Hand = [attack, guard with { Ready = false }] }, "出「挥爪」");
        Check(sample with { Mode = "tutorial", Hand = [] }, "结束回合");
        Check(sample with { Hand = [attack with { Ready = false, Landed = false }] }, "等待发牌");
        Check(sample with { Busy = true }, "等待结算");
        Check(sample with { Choice = new("ExhaustHand", [attack, charge]) }, "消耗「挥爪」");
        Check(sample with { Choice = new("Scry", [attack, charge]) }, "选入「吐纳」");
        var continuation = sample with { Combo = ["a"], ComboMs = 2600,
            Plan = new(2, ["盘尾"], "回锋", 25, 32, false) };
        if (Advisor.Recommend(continuation).Sequence != "回锋  ·  盘尾") throw new InvalidOperationException("Combo continuation");
        Check(sample with { Plan = new(0, [], null, 30, 32, false) }, "结束回合");
        Console.WriteLine("ADVISOR_SELF_TEST_PASS");
        return 0;
    }

    private static void Check(Snapshot snapshot, string title, string? reason = null)
    {
        var advice = Advisor.Recommend(snapshot);
        if (advice.Title != title || (reason is not null && !advice.Reason.Contains(reason, StringComparison.Ordinal)))
            throw new InvalidOperationException($"Expected {title}, got {advice}");
    }

    public static async Task<int> ProbeAsync(string mode)
    {
        var reconnect = mode == "reconnect";
        var firstGame = false;
        var disconnected = false;
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(reconnect ? 60 : 20));
        try
        {
            while (!timeout.IsCancellationRequested)
            {
                var snapshot = await PipeFeed.ReadAsync(timeout.Token);
                if (snapshot is null)
                {
                    disconnected |= firstGame;
                    continue;
                }
                if (snapshot.Mode != (reconnect ? "tutorial" : mode) || snapshot.Busy || !snapshot.Hand.Any(c => c.Ready)) continue;
                if (mode == "duel" && snapshot.Plan is not { Samples: 32 }) continue;
                var result = Advisor.Recommend(snapshot);
                var legal = snapshot.Hand.Any(c => c.Ready && result.Title == $"出「{c.Name}」");
                if (!legal && !(snapshot.CanEnd && result.Title == "结束回合")) return 2;
                if (reconnect && !disconnected)
                {
                    firstGame = true;
                    continue;
                }
                Console.WriteLine($"ADVISOR_PIPE_PASS {mode} {result.Title} {result.Sequence} wins={snapshot.Plan?.Wins}");
                return 0;
            }
        }
        catch (OperationCanceledException) when (timeout.IsCancellationRequested) { }
        return 1;
    }
}
