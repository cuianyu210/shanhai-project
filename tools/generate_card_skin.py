"""Project-owned restrained card frames. Does not alter card art or content."""
from pathlib import Path

root=Path(__file__).resolve().parents[1]/"images/cards/default"
for name,accent in [("attack","#a76d82"),("skill","#649c92"),("rare","#9b82ad")]:
    (root/f"frame_{name}.svg").write_text(f'''<svg xmlns="http://www.w3.org/2000/svg" width="300" height="422" viewBox="0 0 300 422">
<path d="M12 5H278L294 21V401L280 417H18L6 405V19Z M24 43H276V233H24Z" fill-rule="evenodd" fill="#142330" stroke="#82908b" stroke-width="1.5"/>
<path d="M18 234H282V399L270 407H29L18 396Z" fill="#d8d1bb"/>
<path d="M19 233H281" fill="none" stroke="{accent}" stroke-width="2"/>
</svg>''',encoding="utf-8")
    (root/f"banner_{name}.svg").write_text(f'''<svg xmlns="http://www.w3.org/2000/svg" width="327" height="83" viewBox="0 0 327 83">
<path d="M14 17H305L315 28V62H13Z" fill="#162733"/>
<path d="M14 62H315" stroke="{accent}" stroke-width="2" fill="none"/>
</svg>''',encoding="utf-8")
(root/"type_plaque.svg").write_text('''<svg xmlns="http://www.w3.org/2000/svg" width="180" height="74" viewBox="0 0 180 74">
<path d="M10 8H170V66H10Z" fill="#d8d1bb"/>
<path d="M26 62H154" stroke="#9ba698" stroke-width="1.5"/>
</svg>''',encoding="utf-8")
print("CARD_SKIN_READY frames=3 banners=3 plaque=1")
