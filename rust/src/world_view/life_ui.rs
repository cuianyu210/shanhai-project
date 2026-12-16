//! Map-space plants and fishing tackle, screen-space journal and interaction panels.
use super::{parchment, rect, text};
use crate::world::{
    World,
    life::{
        CAPACITY, COST, CROPS, DAYS, FISH_LIMIT, FISH_WIDTH, Focus, GOODS, Life, PERFECT, PLOTS,
        Panel,
    },
};
use godot::{
    classes::{ColorRect, Label, Line2D, Node2D, Sprite2D, Texture2D},
    prelude::*,
};

fn v(x: f32, y: f32) -> Vector2 {
    Vector2::new(x, y)
}
fn jade() -> Color {
    Color::from_rgb(0.56, 0.89, 0.76)
}
fn sprite(
    map: &mut Gd<Node2D>,
    name: &str,
    asset: &str,
    frames: i32,
    pos: Vector2,
    z: i32,
) -> Gd<Sprite2D> {
    let mut s = Sprite2D::new_alloc();
    s.set_name(name);
    s.set_texture(&load::<Texture2D>(&format!(
        "res://images/world/{asset}.png"
    )));
    s.set_hframes(frames);
    s.set_position(pos);
    s.set_scale(Vector2::splat(0.25));
    s.set_z_index(z);
    map.add_child(&s);
    s
}

pub(super) struct Tackle {
    root: Gd<Node2D>,
    line: Gd<Line2D>,
    bobber: Gd<Line2D>,
}
impl Tackle {
    pub(super) fn new(map: &mut Gd<Node2D>, name: &str) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name(name);
        root.set_z_index(2);
        map.add_child(&root);
        let mut stroke = |width: f32, color: &str, points: &[Vector2]| {
            let mut line = Line2D::new_alloc();
            line.set_width(width);
            line.set_default_color(Color::from_html(color).unwrap());
            line.set_points(&PackedVector2Array::from(points));
            root.add_child(&line);
            line
        };
        let pole = [v(4., -18.), v(24., -38.), v(38., -48.), v(48., -51.)];
        stroke(2.4, "#252327", &pole);
        stroke(1.2, "#edbd77", &pole);
        let line = stroke(0.7, "#f4dfaf", &[]);
        let bobber = stroke(3.6, "#fa6334", &[v(0., -5.), v(0., 1.)]);
        Self { root, line, bobber }
    }
    fn render(&mut self, w: &World) {
        let time = if w.arrival() == Some(crate::world::save::Arrival::Fishing) {
            Some(w.arrival_time())
        } else if w.life().panel == Panel::Fishing {
            Some(w.life().fishing_time)
        } else {
            None
        };
        self.pose(w.player(), time, 4.);
    }
    pub(super) fn pose(&mut self, [x, y]: [f32; 2], time: Option<f32>, drift: f32) {
        self.root.set_visible(time.is_some());
        if let Some(t) = time {
            self.root.set_position(v(x, y));
            let end = v(883. - x, drift + (t * 8.).sin() * 1.5);
            self.line.set_points(&PackedVector2Array::from(&[
                v(48., -51.),
                v(62., -31.),
                end,
            ]));
            self.bobber.set_position(end);
        }
    }
}

const WIDTH: f32 = 680.;
const TRACK: f32 = 560.;
pub(super) struct LifeUi {
    fields: Vec<Gd<Sprite2D>>,
    focus: Option<Gd<Sprite2D>>,
    tackle: Option<Tackle>,
    strip: Gd<ColorRect>,
    status: Gd<Label>,
    notice: Gd<ColorRect>,
    message: Gd<Label>,
    panel: Gd<ColorRect>,
    title: Gd<Label>,
    rows: Vec<Gd<Label>>,
    footer: Gd<Label>,
    track: Gd<ColorRect>,
    target: Gd<ColorRect>,
    cursor: Gd<ColorRect>,
}
impl LifeUi {
    pub(super) fn new(ui: &mut Gd<Node>) -> Self {
        let mut strip = parchment(ui, "Almanac", Vector2::ZERO, v(575., 54.));
        strip.set_z_index(5);
        let status = text(
            &mut strip.clone().upcast(),
            "Stock",
            "",
            v(0., 11.),
            v(575., 34.),
            21,
        );
        let mut notice = parchment(ui, "Notice", Vector2::ZERO, v(480., 50.));
        notice.set_z_index(12);
        let mut message = text(
            &mut notice.clone().upcast(),
            "Message",
            "",
            v(0., 8.),
            v(480., 33.),
            22,
        );
        message.add_theme_color_override("font_color", jade());
        let mut panel = parchment(ui, "VillageLife", Vector2::ZERO, v(WIDTH, 420.));
        panel.set_z_index(10);
        let mut inner = panel.clone().upcast();
        let title = text(&mut inner, "Title", "", v(0., 18.), v(WIDTH, 44.), 30);
        rect(
            &mut inner,
            v(36., 74.),
            v(WIDTH - 72., 1.),
            Color::from_rgba(0.93, 0.73, 0.48, 0.6),
        );
        let rows = (0..6)
            .map(|i| {
                let mut row = text(
                    &mut inner,
                    &format!("Row{i}"),
                    "",
                    v(0., 90. + i as f32 * 43.),
                    v(WIDTH, 36.),
                    22,
                );
                if i == 0 {
                    row.add_theme_color_override("font_color", jade());
                }
                row
            })
            .collect();
        let mut footer = text(&mut inner, "Keys", "", Vector2::ZERO, v(WIDTH, 38.), 23);
        footer.add_theme_color_override("font_color", jade());
        let mut track = rect(
            &mut inner,
            v((WIDTH - TRACK) / 2., 147.),
            v(TRACK, 22.),
            Color::from_rgb(0.22, 0.33, 0.33),
        );
        track.set_name("Cast");
        let mut bar = track.clone().upcast();
        let target = rect(
            &mut bar,
            Vector2::ZERO,
            v(TRACK * 2. * FISH_WIDTH, 22.),
            Color::from_rgb(0.24, 0.76, 0.59),
        );
        rect(
            &mut target.clone().upcast(),
            v(TRACK * (FISH_WIDTH - PERFECT), 0.),
            v(TRACK * 2. * PERFECT, 22.),
            Color::from_rgb(1., 0.68, 0.23),
        );
        let cursor = rect(&mut bar, Vector2::ZERO, v(5., 42.), Color::WHITE);
        Self {
            fields: Vec::new(),
            focus: None,
            tackle: None,
            strip,
            status,
            notice,
            message,
            panel,
            title,
            rows,
            footer,
            track,
            target,
            cursor,
        }
    }
    pub(super) fn load_map(&mut self, map: &mut Gd<Node2D>, id: &str) {
        self.fields.clear();
        self.focus = None;
        self.tackle = None;
        let signs: &[(i32, f32, f32)] = match id {
            "village" => {
                for (i, [x, y]) in PLOTS.into_iter().enumerate() {
                    self.fields.push(sprite(
                        map,
                        &format!("Plot{i}"),
                        "fields",
                        10,
                        v(x, y - 7.),
                        -1,
                    ));
                }
                self.focus = Some(sprite(
                    map,
                    "FieldFocus",
                    "field_focus",
                    1,
                    Vector2::ZERO,
                    1,
                ));
                self.tackle = Some(Tackle::new(map, "Tackle"));
                &[(0, 418., 467.), (1, 668., 358.), (2, 823., 258.)]
            }
            "inn" => &[(3, 158., 117.)],
            _ => &[],
        };
        for &(i, x, y) in signs {
            let mut sign = sprite(map, &format!("LifeSign{i}"), "life_signs", 4, v(x, y), 1);
            sign.set_scale(Vector2::splat(0.31));
            sign.set_frame(i);
        }
    }
    pub(super) fn render(&mut self, w: &World, size: Vector2, settings: bool) {
        let l = w.life();
        for (field, plot) in self.fields.iter_mut().zip(&l.plots) {
            field.set_frame(plot.frame());
        }
        if let Some(mark) = &mut self.focus {
            if let Some(Focus::Plot(i)) = w.focus() {
                let [x, y] = PLOTS[i];
                mark.set_position(v(x, y));
                mark.show();
            } else {
                mark.hide();
            }
        }
        if let Some(t) = &mut self.tackle {
            t.render(w);
        }
        let show = !settings && w.speech().is_none();
        self.strip.set_visible(show);
        self.strip.set_position(v(size.x - 603., 27.));
        self.status.set_text(&format!(
            "第 {} 日     {} 文     水壶 {}/{}     {}种 ×{}     B  行囊",
            l.day, l.coins, l.water, CAPACITY, CROPS[l.selected], l.seeds[l.selected]
        ));
        self.notice.set_visible(show && !l.notice.is_empty());
        self.notice
            .set_position(v((size.x - 480.) / 2., size.y - 130.));
        self.message.set_text(l.notice.as_str());
        self.panel.set_visible(show && l.modal());
        if show && l.modal() {
            self.menu(l, size);
        }
    }
    fn menu(&mut self, l: &Life, size: Vector2) {
        let fishing = l.panel == Panel::Fishing;
        self.track.set_visible(fishing);
        let (title, lines, keys, height) = match l.panel {
            Panel::Guide => (
                "汤谷  ·  行囊",
                vec![
                    format!(
                        "菘菜种 ×{}     赤粟种 ×{}     今日高价  {}",
                        l.seeds[0],
                        l.seeds[1],
                        GOODS[l.special()]
                    ),
                    format!(
                        "菘菜 ×{}     赤粟 ×{}     银鲫 ×{}     金鳞 ×{}",
                        l.bag[0], l.bag[1], l.bag[2], l.bag[3]
                    ),
                    "客舍往南，站在田里按 E 翻土、播种、浇水。".into(),
                    format!(
                        "Q 换种，井边按 E 打水。菘菜浇 {} 天，赤粟浇 {} 天。",
                        DAYS[0], DAYS[1]
                    ),
                    "到客舍左侧床边过夜，浇过水才生长。成熟后按 E 采收。".into(),
                    "沿北街向东到河边钓鱼，井东青篷摊卖货、买种。".into(),
                ],
                "B / Esc  收起",
                410.,
            ),
            Panel::Market => {
                let mut lines = vec![format!(
                    "今日高价  {}      行囊共可售 {} 文",
                    GOODS[l.special()],
                    l.value()
                )];
                for (i, name) in GOODS.iter().enumerate() {
                    lines.push(format!(
                        "{}     × {}       每份 {} 文",
                        name,
                        l.bag[i],
                        l.price(i)
                    ));
                }
                lines.push(format!(
                    "1  买菘菜种  {} 文          2  买赤粟种  {} 文",
                    COST[0], COST[1]
                ));
                (
                    "青篷市  ·  货单",
                    lines,
                    "E  卖出全部收成          Esc  离开",
                    410.,
                )
            }
            Panel::Rest => (
                "客舍  ·  歇息",
                vec![
                    format!("睡到第 {} 日清晨？", l.day + 1),
                    format!(
                        "已浇水 {} 块地，没浇水的庄稼会等你。",
                        l.plots.iter().filter(|p| p.wet).count()
                    ),
                ],
                "E  入睡          Esc  先不睡",
                245.,
            ),
            Panel::Fishing => {
                self.target
                    .set_position(v((l.target - FISH_WIDTH) * TRACK, 0.));
                self.cursor.set_position(v(l.cursor() * TRACK - 2.5, -10.));
                (
                    "河湾  ·  垂钓",
                    vec![format!(
                        "青色收竿得银鲫，金色得金鳞       {:.1} 秒",
                        FISH_LIMIT - l.fishing_time
                    )],
                    "E  收竿          Esc  收线离开",
                    245.,
                )
            }
            Panel::None => return,
        };
        self.panel.set_size(v(WIDTH, height));
        self.panel.set_position(v(
            (size.x - WIDTH) / 2.,
            if fishing {
                size.y - height - 34.
            } else {
                (size.y - height) / 2.
            },
        ));
        self.title.set_text(title);
        for (i, row) in self.rows.iter_mut().enumerate() {
            row.set_visible(i < lines.len());
            if let Some(s) = lines.get(i) {
                row.set_text(s.as_str());
            }
        }
        self.footer.set_position(v(0., height - 55.));
        self.footer.set_text(keys);
    }
}
