namespace Shanhai.Advisor;

internal sealed class AdvisorWindow : Form
{
    private readonly CancellationTokenSource cancel = new();
    private readonly Label status = new();
    private readonly Label title = new();
    private readonly Label reason = new();
    private readonly Label sequence = new();
    private readonly Label forecast = new();
    private readonly Label threat = new();
    private readonly ListView hand = new();

    public AdvisorWindow()
    {
        Text = "山海 Project · 出牌助手";
        Icon = Icon.ExtractAssociatedIcon(Environment.ProcessPath!)!;
        AutoScaleMode = AutoScaleMode.Dpi;
        ClientSize = new Size(462, 560);
        MinimumSize = new Size(425, 500);
        Font = new Font("Microsoft YaHei UI", 10F);
        BackColor = Color.FromArgb(21, 27, 26);
        ForeColor = Color.FromArgb(232, 235, 227);
        var layout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 1, RowCount = 9,
            Padding = new Padding(16, 12, 16, 12) };
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        Add(status, 26, Color.FromArgb(147, 184, 166));
        Add(title, 42, Color.FromArgb(148, 226, 193));
        title.Font = new Font(Font.FontFamily, 16F, FontStyle.Bold);
        Add(reason, 62, ForeColor);
        Add(sequence, 52, Color.FromArgb(236, 192, 137));
        Add(forecast, 34, Color.FromArgb(157, 210, 198));
        Add(threat, 50, ForeColor);
        hand.Dock = DockStyle.Fill;
        hand.View = View.Details;
        hand.FullRowSelect = true;
        hand.MultiSelect = false;
        hand.BackColor = Color.FromArgb(31, 40, 37);
        hand.ForeColor = ForeColor;
        hand.Columns.Add("位置", 60);
        hand.Columns.Add("卡牌", 146);
        hand.Columns.Add("费用", 55);
        hand.Columns.Add("状态", 76);
        layout.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        layout.Controls.Add(hand);
        var pin = new CheckBox { Text = "窗口置顶", AutoSize = true, Anchor = AnchorStyles.Left,
            Margin = new Padding(0, 8, 0, 0) };
        pin.CheckedChanged += (_, _) => TopMost = pin.Checked;
        layout.RowStyles.Add(new RowStyle(SizeType.Absolute, 36));
        layout.Controls.Add(pin);
        Controls.Add(layout);
        ShowWaiting("等待游戏");
        Shown += async (_, _) => await ListenAsync();

        void Add(Label label, float height, Color color)
        {
            label.Dock = DockStyle.Fill;
            label.ForeColor = color;
            label.Margin = Padding.Empty;
            layout.RowStyles.Add(new RowStyle(SizeType.Absolute, height));
            layout.Controls.Add(label);
        }
    }

    protected override void OnFormClosed(FormClosedEventArgs e)
    {
        cancel.Cancel();
        base.OnFormClosed(e);
    }

    private async Task ListenAsync()
    {
        var token = cancel.Token;
        var connectedOnce = false;
        try
        {
            while (!token.IsCancellationRequested)
            {
                try
                {
                    var s = await PipeFeed.ReadAsync(token);
                    if (token.IsCancellationRequested) break;
                    if (s is null) ShowWaiting(connectedOnce ? "等待重连" : "等待游戏");
                    else
                    {
                        connectedOnce = true;
                        ShowSnapshot(s, await Task.Run(() => Advisor.Recommend(s), token));
                    }
                }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException)
                {
                    if (token.IsCancellationRequested) break;
                    ShowWaiting(connectedOnce ? "等待重连" : "等待游戏");
                    await Task.Delay(500, token);
                }
            }
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested) { }
        finally { cancel.Dispose(); }
    }

    private void ShowWaiting(string message)
    {
        status.Text = "山海 Project";
        title.Text = message;
        reason.Text = sequence.Text = forecast.Text = threat.Text = "";
        hand.Items.Clear();
    }

    private void ShowSnapshot(Snapshot s, Advice result)
    {
        if (IsDisposed) return;
        status.Text = $"已连接 · {(s.Mode == "tutorial" ? "教学" : "正式决斗")}  ·  回合 {s.Turn}  ·  能量 {s.Energy}  ·  生命 {s.Hp}/{s.MaxHp}";
        title.Text = result.Title;
        reason.Text = result.Reason;
        sequence.Text = result.Sequence ?? "";
        forecast.Text = s.Plan is { Samples: > 0 } plan
            ? $"模拟胜率 {100.0 * plan.Wins / plan.Samples:F0}%  ·  {plan.Wins}/{plan.Samples} 胜" : "";
        if (s.ComboMs > 0 && s.Combo.Length > 0)
            forecast.Text += $"   连招已出 {s.Combo.Length} 张 · 剩 {s.ComboMs / 1000.0:F1} 秒";
        threat.Text = s.Phase == "Finished" ? "" :
            $"金乌 {s.EnemyHp} 生命  ·  护盾 {s.EnemyShield}\n{s.Intent}  ·  {Math.Max(0, s.EnemyCounter)} 张  ·  " +
            (s.Incoming.Length > 0 ? string.Join(" / ", s.Incoming) : "无直接伤害");
        var cards = s.Phase == "Finished" ? [] : s.Choice?.Cards ?? s.Hand;
        hand.BeginUpdate();
        hand.Items.Clear();
        foreach (var c in cards)
        {
            var item = new ListViewItem([c.Position.ToString(), c.Name, c.Cost.ToString(),
                s.Choice is not null ? "候选" : c.Ready ? "可出" : "不可出"]);
            item.ForeColor = c.Ready || s.Choice is not null ? ForeColor : Color.FromArgb(160, 167, 161);
            if (s.Plan?.Position == c.Position)
            {
                item.BackColor = Color.FromArgb(44, 89, 77);
                item.ForeColor = Color.White;
                item.SubItems[3].Text = "推荐";
            }
            hand.Items.Add(item);
        }
        hand.EndUpdate();
    }
}
