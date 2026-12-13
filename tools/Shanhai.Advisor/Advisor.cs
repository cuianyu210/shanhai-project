namespace Shanhai.Advisor;

internal sealed record Status(int Hunt = 0, int Stun = 0, int Radiance = 0,
    int Exposed = 0, bool NoDraw = false, bool Invulnerable = false);
internal sealed record Effect(string Op, int Amount = 0, int Hits = 1, int Count = 0,
    string? Status = null, string? Target = null, int ExposedBonus = 0, int WeakBonus = 0);
internal sealed record Card(string Key, string Name, int Cost, string Target, int Position,
    Effect[] Effects, bool Exhaust, bool Ready, bool Landed);
internal sealed record Recipe(string Name, string[] Sequence, Effect[] Effects);
internal sealed record Choice(string Kind, Card[] Cards);
internal sealed record Snapshot(int Version, string Mode, string Phase, int Turn, bool Busy, bool CanEnd,
    int Energy, int Hp, int MaxHp, int Shield, Status AllyStatus, Status EnemyStatus, int HandLimit,
    int EnemyHp, int EnemyShield, int Threshold, int EnemyCounter, int[] Incoming, string Intent,
    Effect[][] Threats, Card[] Hand, Choice? Choice, Recipe[] Recipes, string[] Combo, int ComboMs, Forecast? Plan = null);
internal sealed record Forecast(int Position, string[] Line, string? Combo, int Wins, int Samples, bool Lethal);
internal sealed record Advice(string Title, string Reason, string? Sequence = null);

internal static class Advisor
{
    private const int SearchDepth = 4;
    private sealed record State(int Energy, int Hp, int Shield, int EnemyHp, int EnemyShield,
        Status Ally, Status Enemy, int Remaining, int Counter, int Draw = 0, int Setup = 0);
    private sealed record Candidate(Card? First, string[] Line, string? Combo, State State, double Score);

    public static Advice Recommend(Snapshot s)
    {
        if (s.Phase == "Finished") return new("战斗已结束", "等待下一场战斗。");
        if (s.Mode == "duel" && s.Plan is { Samples: > 0 } plan && (!s.Busy || s.Choice is not null))
        {
            if (plan.Position == 0 && s.CanEnd && s.Choice is null)
                return new("结束回合", "本轮收手的模拟结果更好。");
            var options = s.Choice?.Cards ?? s.Hand;
            var pick = options.FirstOrDefault(c => c.Position == plan.Position);
            if (pick is not null && s.Choice is not null)
                return new($"{(s.Choice.Kind == "Scry" ? "选入" : "消耗")}「{pick.Name}」", $"候选第 {pick.Position} 张 · 已比较选牌后的走法。");
            if (pick is { Ready: true } && plan.Line.FirstOrDefault() == pick.Name)
            {
                var route = plan.Combo is null ? null : $"{plan.Combo}  ·  {string.Join(" → ", plan.Line)}";
                var note = plan.Lethal ? " 预计可触发终局。" : plan.Combo is not null && s.EnemyCounter < plan.Line.Length ? " 金乌会插招。" : "";
                return new($"出「{pick.Name}」", Position(pick) + note, route);
            }
        }
        if (s.Mode == "duel" && !s.Busy && s.Choice is null && s.Hand.Any(c => !c.Landed))
            return new("等待发牌", "手牌落位后重新计算。");
        if (s.Choice is { Cards.Length: > 0 } choice)
        {
            var keep = choice.Kind == "Scry";
            var best = (keep ? choice.Cards.OrderByDescending(c => CardValue(c, s))
                             : choice.Cards.OrderBy(c => CardValue(c, s))).First();
            return new($"{(keep ? "选入" : "消耗")}「{best.Name}」",
                $"候选第 {best.Position} 张。{(keep ? "更适合当前手牌和战况。" : "在当前手牌中的用途相对少。")}");
        }
        if (s.Busy || s.Phase is "Enemy" or "Selecting" or "Evolving")
            return new("等待结算", "结算完成后重新计算。");
        var hand = s.Hand.Where(c => c.Ready || (c.Landed && c.Cost > s.Energy)).ToArray();
        if (s.Mode == "tutorial")
        {
            if (hand.FirstOrDefault(c => c.Ready) is { } guided)
                return new($"出「{guided.Name}」", Position(guided) + " 当前教学步骤。");
            return s.CanEnd ? new("结束回合", "当前教学步骤。") : new("等待教学", "等待发牌或演出完成。");
        }
        if (!hand.Any(c => c.Ready) && !s.CanEnd) return new("等待操作窗口", "暂时没有可提交的动作。");
        if (!hand.Any(c => c.Ready) && s.Hand.Any(c => !c.Landed))
            return new("等待发牌", "手牌落位后重新计算。");

        var initial = new State(s.Energy, s.Hp, s.Shield, s.EnemyHp, s.EnemyShield,
            s.AllyStatus, s.EnemyStatus, s.Hand.Length, s.EnemyCounter);
        Candidate? bestLine = s.CanEnd ? new(null, [], null, initial, Value(initial, s)) : null;
        var prefix = s.ComboMs > 0 ? s.Combo : [];
        Search(initial, 0, prefix, [], [], null, null);
        if (bestLine is not { First: { } card } chosen)
            return new("结束回合", "继续出牌的预估收益较低。" + Risk(initial, s));
        var state = chosen.State;
        var reasons = new List<string> { Position(card) };
        if (state.EnemyHp <= s.Threshold) reasons.Add("这条路线可触发终局。");
        else
        {
            var damage = s.EnemyHp - state.EnemyHp;
            if (damage > 0) reasons.Add($"预计削减金乌 {damage} 点生命。");
            if (state.Shield > s.Shield || state.Enemy.Stun > s.EnemyStatus.Stun)
                reasons.Add($"应对当前预告，预计承伤 {RiskAmount(state, s)} 点。");
            if (state.Draw > 0) reasons.Add("获得新牌后重新判断。");
        }
        if (chosen.Combo is { } combo) reasons.Add($"可接「{combo}」。");
        return new($"出「{card.Name}」", string.Join(" ", reasons),
            chosen.Line.Length > 1 ? string.Join(" → ", chosen.Line) : null);

        void Search(State state, int mask, string[] progress, string[] used, string[] names,
            Card? first, string? lastCombo)
        {
            if (names.Length >= SearchDepth || state.EnemyHp <= s.Threshold || state.Counter <= 0) return;
            for (var i = 0; i < hand.Length; i++)
            {
                var card = hand[i];
                if ((mask & (1 << i)) != 0 || (first is null && !card.Ready) || card.Cost > state.Energy ||
                    (state.Remaining < 2 && card.Effects.Any(e => e.Op == "exhaust_choice"))) continue;
                var next = Apply(state with { Energy = state.Energy - card.Cost,
                    Remaining = state.Remaining - 1, Counter = state.Counter - 1 }, card.Effects, s);
                var sequence = progress.Append(card.Key).ToArray();
                var stopForChoice = card.Effects.Any(e => e.Op is "scry" or "exhaust_choice");
                var matches = s.Recipes.Where(r => !used.Contains(r.Name) &&
                    r.Sequence.Length >= sequence.Length && r.Sequence.Take(sequence.Length).SequenceEqual(sequence)).ToArray();
                var completed = stopForChoice ? null : matches.FirstOrDefault(r => r.Sequence.Length == sequence.Length);
                if (completed is not null && next.EnemyHp > s.Threshold)
                    next = Apply(next, completed.Effects, s);
                var line = names.Append(card.Name).ToArray();
                var combo = completed?.Name ?? lastCombo;
                var value = Value(next, s) - .45 * line.Length;
                if (bestLine is null || value > bestLine.Score)
                    bestLine = new(first ?? card, line, combo, next, value);
                if (!stopForChoice && next.Draw == state.Draw)
                    Search(next, mask | (1 << i), matches.Length == 0 || completed is not null ? [] : sequence,
                        completed is null ? used : used.Append(completed.Name).ToArray(), line, first ?? card, combo);
            }
        }
    }

    private static string Position(Card c) => $"手牌从左第 {c.Position} 张 · {c.Cost} 费 · " +
        (c.Target == "enemy" ? "指向金乌。" : "拖向战场中央。");
    private static int CardValue(Card c, Snapshot s) => c.Effects.Sum(e => e.Op switch
    {
        "damage" => e.Amount * e.Hits, "shield" => Math.Min(e.Amount, s.Incoming.Sum()),
        "energy" => 6 * e.Amount, "draw" => s.AllyStatus.NoDraw ? 0 : 4 * e.Count,
        "heal" => Math.Min(s.MaxHp - s.Hp, e.Amount), "status" => 3 * e.Amount, _ => 1
    }) - c.Cost * 2 + (s.Recipes.Any(r => r.Sequence.Contains(c.Key)) ? 2 : 0);

    private static State Apply(State v, Effect[] effects, Snapshot s)
    {
        var bonus = (v.Ally.Hunt > 0 ? 3 : 0) + (v.Ally.Radiance > 0 ? 2 : 0) - (v.Ally.Stun > 0 ? 3 : 0);
        if (effects.Any(e => e.Op == "damage")) v = v with { Ally = v.Ally with {
            Hunt = Math.Max(0, v.Ally.Hunt - 1), Radiance = Math.Max(0, v.Ally.Radiance - 1), Stun = Math.Max(0, v.Ally.Stun - 1) } };
        foreach (var e in effects)
        {
            if (v.EnemyHp <= s.Threshold) break;
            switch (e.Op)
            {
                case "damage":
                    var raw = Math.Max(0, e.Amount + bonus + (v.Enemy.Exposed > 0 ? e.ExposedBonus : 0) + (v.Enemy.Stun > 0 ? e.WeakBonus : 0));
                    for (var i = 0; i < e.Hits && v.EnemyHp > s.Threshold; i++)
                    {
                        var hit = raw + (v.Enemy.Exposed > 0 ? 3 : 0);
                        v = v with { EnemyHp = Math.Max(0, v.EnemyHp - Math.Max(0, hit - v.EnemyShield)),
                            EnemyShield = Math.Max(0, v.EnemyShield - hit), Enemy = v.Enemy with { Exposed = Math.Max(0, v.Enemy.Exposed - 1) } };
                    }
                    break;
                case "shield": v = v with { Shield = v.Shield + e.Amount }; break;
                case "heal": v = v with { Hp = Math.Min(s.MaxHp, v.Hp + e.Amount) }; break;
                case "energy": v = v with { Energy = Math.Min(255, v.Energy + e.Amount) }; break;
                case "exhaust_choice": v = v with { Remaining = Math.Max(0, v.Remaining - 1) }; break;
                case "draw" or "scry" when !v.Ally.NoDraw:
                    var n = Math.Max(0, Math.Min(e.Op == "scry" ? 1 : e.Count, s.HandLimit - v.Remaining));
                    v = v with { Draw = v.Draw + n, Remaining = v.Remaining + n }; break;
                case "status" when e.Target == "enemy":
                    v = v with { Enemy = e.Status == "weak" ? v.Enemy with { Stun = v.Enemy.Stun + e.Amount }
                        : v.Enemy with { Exposed = v.Enemy.Exposed + (e.Status == "exposed" ? e.Amount : 0) } }; break;
                case "status":
                    v = e.Status switch
                    {
                        "hunt" => v with { Ally = v.Ally with { Hunt = v.Ally.Hunt + e.Amount } },
                        "radiance" => v with { Ally = v.Ally with { Radiance = v.Ally.Radiance + e.Amount } },
                        "exposed" => v with { Ally = v.Ally with { Exposed = v.Ally.Exposed + e.Amount } },
                        "no_draw" => v with { Ally = v.Ally with { NoDraw = true } },
                        "retain" => v with { Setup = Math.Max(v.Setup, Math.Min(v.Remaining, 4)) },
                        _ => v
                    }; break;
            }
        }
        return v;
    }

    private static int RiskAmount(State v, Snapshot s)
    {
        if (v.Ally.Invulnerable) return 0;
        var damage = 0;
        var attacker = v.Enemy;
        var to = v.Ally;
        foreach (var part in s.Threats)
        {
            var bonus = 0;
            if (part.Any(e => e.Op == "damage"))
            {
                bonus = (attacker.Hunt > 0 ? 3 : 0) + (attacker.Radiance > 0 ? 2 : 0) - (attacker.Stun > 0 ? 3 : 0);
                attacker = attacker with { Stun = Math.Max(0, attacker.Stun - 1), Hunt = Math.Max(0, attacker.Hunt - 1),
                    Radiance = Math.Max(0, attacker.Radiance - 1) };
            }
            foreach (var effect in part)
            {
                if (effect.Op == "damage")
                {
                    var amount = Math.Max(0, effect.Amount + bonus + (to.Exposed > 0 ? effect.ExposedBonus : 0)
                        + (to.Stun > 0 ? effect.WeakBonus : 0));
                    for (var i = 0; i < effect.Hits; i++)
                    {
                        damage += amount + (to.Exposed > 0 ? 3 : 0);
                        to = to with { Exposed = Math.Max(0, to.Exposed - 1) };
                    }
                }
                else if (effect is { Op: "status", Target: "own", Status: "radiance" })
                    attacker = attacker with { Radiance = attacker.Radiance + effect.Amount };
                else if (effect is { Op: "status", Target: "enemy", Status: "weak" })
                    to = to with { Stun = to.Stun + effect.Amount };
            }
        }
        return Math.Max(0, damage - v.Shield);
    }

    private static string Risk(State v, Snapshot s) => RiskAmount(v, s) >= v.Hp ? " 当前预告可能致命。" : "";
    private static double Value(State v, Snapshot s)
    {
        if (v.EnemyHp <= s.Threshold) return 10000;
        var risk = RiskAmount(v, s);
        var dead = risk >= v.Hp;
        var danger = s.Hp <= s.MaxHp / 3 ? 2.5 : 1.35;
        return (dead ? -1000 : 0) + (s.EnemyHp - v.EnemyHp) + .35 * (s.EnemyShield - v.EnemyShield)
            + danger * (v.Hp - risk - s.Hp) + 3.3 * v.Draw + v.Setup + .5 * (v.Energy - s.Energy)
            + 1.25 * (v.Ally.Hunt - s.AllyStatus.Hunt) + 1.1 * (v.Ally.Radiance - s.AllyStatus.Radiance)
            + .8 * (v.Enemy.Exposed - s.EnemyStatus.Exposed) + .6 * (v.Enemy.Stun - s.EnemyStatus.Stun)
            + (v.Counter > 0 ? 0 : -2);
    }
}
