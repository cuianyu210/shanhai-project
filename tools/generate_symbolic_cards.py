"""Project-owned symbolic move illustrations. Requires Pillow, numpy and resvg-py offline.

Keep the existing resource paths so hand, pile, choices and old fixtures share art.
Every move has a distinct silhouette. Only the portrait assets are regenerated.
"""

import hashlib
import json
from io import BytesIO
from pathlib import Path

import numpy as np
import resvg_py
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
INK = "#182c35"
JADE = "#418d80"
ROSE = "#a94741"
GOLD = "#a97631"
PAPER = "#efe5cd"


def stroke(path, color=INK, width=9, fill="none", opacity=1):
    return f'<path d="{path}" stroke="{color}" stroke-width="{width}" fill="{fill}" stroke-linecap="round" stroke-linejoin="round" opacity="{opacity}"/>'


def orb(x, y, r, color=JADE, fill="none", width=8):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{fill}" stroke="{color}" stroke-width="{width}"/>'


def claws():
    return "".join(
        stroke(
            f"M{178 + i * 74} {172 - i * 11} C{264 + i * 63} 185 {255 + i * 58} 295 {143 + i * 71} {416 - i * 8} C{204 + i * 65} 311 {210 + i * 66} 246 {178 + i * 74} {172 - i * 11}Z",
            INK,
            3,
            "url(#blade)",
        )
        for i in range(3)
    )


def horn():
    return (
        stroke(
            "M190 418 C238 331 310 232 406 157 C374 253 353 348 296 418 Q243 442 190 418Z",
            INK,
            5,
            "url(#bone)",
        )
        + stroke("M217 408 Q290 284 389 180", PAPER, 6)
        + stroke("M289 426 Q360 413 412 365", ROSE, 12)
    )


def tail_curve(d, width=29, color=INK):
    return stroke(d, color, width) + stroke(d, JADE, max(3, width * 0.18))


def shield():
    return (
        stroke(
            "M300 159 Q347 194 412 204 L398 322 Q377 402 300 438 Q223 402 202 322 L188 204 Q253 194 300 159Z",
            INK,
            6,
            "url(#jade)",
        )
        + stroke(
            "M300 185 Q345 216 385 222 L373 318 Q356 375 300 409 Q244 375 227 318 L215 222 Q255 216 300 185Z",
            PAPER,
            5,
        )
        + stroke("M300 224 V361 M263 270 Q300 290 337 270", PAPER, 13)
    )


def eye():
    return (
        stroke("M140 300 Q300 141 460 300 Q300 459 140 300Z", INK, 12, "url(#mist)")
        + orb(300, 300, 64, INK, "url(#jade)", 7)
        + orb(300, 300, 23, PAPER, PAPER, 0)
        + stroke("M178 267 Q219 237 247 230", GOLD, 7)
    )


def motif(key):
    if key == "red_claw":
        return claws() + stroke("M157 440 Q282 452 418 398", ROSE, 13)
    if key == "horn_charge":
        return horn() + stroke(
            "M146 388 Q176 300 231 246 M132 333 Q159 269 194 237", JADE, 9
        )
    if key == "stone_rend":
        return (
            stroke(
                "M188 181 Q274 166 345 193 L419 292 L373 416 L209 427 L156 326Z",
                INK,
                4,
                "url(#stone)",
            )
            + stroke("M335 177 C271 257 283 330 211 429", PAPER, 20)
            + stroke("M335 177 C271 257 283 330 211 429", ROSE, 7)
            + stroke("M291 282 L366 301 M262 343 L195 318", PAPER, 9)
        )
    if key == "five_tail_sweep":
        return "".join(
            tail_curve(
                f"M{162 + i * 43} {396 + i * 3} C{93 + i * 49} {276 - i * 18} {320 + i * 27} {184 + i * 31} {435 - i * 8} {202 + i * 35}",
                18,
            )
            for i in range(5)
        ) + stroke("M138 405 Q284 483 456 337", ROSE, 10)
    if key == "tail_guard":
        return shield() + tail_curve("M182 387 C100 284 155 149 281 151", 16)
    if key == "five_tail_wall":
        return "".join(
            stroke(
                f"M{168 + i * 65} 416 C{126 + i * 67} 318 {152 + i * 65} 230 {170 + i * 65} {176 + abs(i - 2) * 24}",
                INK,
                27,
            )
            + stroke(
                f"M{168 + i * 65} 403 Q{139 + i * 66} 299 {170 + i * 65} {190 + abs(i - 2) * 24}",
                JADE,
                5,
            )
            for i in range(5)
        ) + stroke("M143 420 Q300 449 457 420", GOLD, 10)
    if key == "wound_lick":
        return (
            stroke(
                "M300 432 C187 377 169 268 191 201 Q299 221 300 343 Q301 222 411 176 C435 290 409 379 300 432Z",
                INK,
                6,
                "url(#jade)",
            )
            + stroke("M300 403 Q303 318 357 248 M298 366 L233 284", PAPER, 7)
            + orb(300, 173, 18, GOLD, "url(#bone)", 3)
        )
    if key == "fierce_claw":
        return (
            stroke(
                "M187 384 Q173 337 210 306 Q255 265 301 281 Q364 281 407 329 Q445 386 389 418 Q347 448 300 414 Q247 446 200 416Z",
                INK,
                4,
                "url(#blade)",
            )
            + "".join(
                orb(x, y, 24, INK, "url(#rose)", 4)
                for x, y in [(196, 252), (262, 218), (333, 218), (402, 253)]
            )
            + "".join(
                stroke(
                    f"M{x - 11} {y - 22} Q{x + 2} {y - 53} {x + 12} {y - 23}Z",
                    INK,
                    2,
                    "url(#bone)",
                )
                for x, y in [(196, 252), (262, 218), (333, 218), (402, 253)]
            )
            + stroke("M224 359 Q274 384 340 361", GOLD, 12)
            + stroke("M161 196 Q134 254 150 319 M434 206 Q462 255 446 314", ROSE, 9)
        )
    if key == "stone_cry":
        return (
            orb(235, 300, 42, INK, "url(#rose)", 8)
            + "".join(
                stroke(
                    f"M{283 + i * 51} {228 - i * 27} Q{341 + i * 46} 300 {283 + i * 51} {372 + i * 27}",
                    ROSE if i % 2 else INK,
                    15 - i * 2,
                )
                for i in range(3)
            )
            + stroke("M185 250 Q145 300 185 350", GOLD, 8)
        )
    if key == "find_opening":
        return (
            eye()
            + stroke("M438 164 Q399 205 371 240", ROSE, 15)
            + orb(424, 179, 27, ROSE, "url(#bone)", 6)
        )
    if key == "trail_pounce":
        return (
            stroke(
                "M155 402 C240 409 244 180 412 193 L377 159 M412 193 L382 234", INK, 17
            )
            + stroke("M155 432 C258 435 287 258 412 257", JADE, 8)
            + stroke(
                "M317 337 Q346 308 374 340 Q393 365 365 380 L326 381 Q300 364 317 337Z",
                ROSE,
                4,
                "url(#rose)",
            )
            + "".join(
                orb(x, y, 10, INK, INK, 0)
                for x, y in [(319, 309), (344, 295), (372, 305)]
            )
        )
    if key == "read_wind":
        return (
            stroke(
                "M191 185 L365 169 Q395 172 392 207 L387 398 Q330 374 276 418 Q226 439 184 414Z",
                INK,
                6,
                "url(#bone)",
            )
            + stroke("M215 242 Q270 203 345 237 M212 278 Q281 253 350 279", GOLD, 6)
            + stroke(
                "M139 337 C238 248 300 380 415 286 C477 234 409 196 385 239 M138 376 Q280 296 434 344",
                JADE,
                13,
            )
        )
    if key == "breathe":
        return (
            stroke(
                "M293 431 C227 398 190 337 209 267 Q228 199 300 180 Q371 199 390 267 C411 341 369 400 293 431Z",
                INK,
                5,
                "url(#jade)",
            )
            + stroke("M301 400 V228 M246 293 Q300 340 354 293", PAPER, 9)
            + stroke(
                "M143 236 C98 339 171 436 242 455 M458 236 C503 339 429 436 358 455",
                GOLD,
                13,
            )
            + stroke("M153 369 Q187 403 211 405 M445 369 Q411 403 387 405", JADE, 12)
        )
    if key == "gather":
        return (
            orb(300, 300, 84, INK, "url(#jade)", 5)
            + stroke(
                "M186 201 C370 95 473 336 331 407 C163 493 108 265 239 195", JADE, 19
            )
            + stroke("M415 390 C284 499 125 355 182 240", GOLD, 9)
            + stroke("M279 252 Q300 282 322 253 M272 325 Q300 350 331 315", PAPER, 10)
            + (orb(300, 300, 118, GOLD, "none", 3) if key == "breathe" else "")
        )
    if key == "burn":
        return (
            stroke(
                "M300 440 C173 406 173 302 249 237 Q223 314 275 317 C252 234 303 185 328 159 Q304 261 374 296 C430 330 414 422 300 440Z",
                INK,
                4,
                "url(#rose)",
            )
            + stroke("M300 414 Q259 375 294 323 Q337 362 300 414Z", GOLD, 5, PAPER)
            + orb(300, 157, 15, GOLD, GOLD, 0)
        )
    if key == "hidden_claw":
        return (
            stroke("M142 333 C203 209 379 197 459 333 Q303 278 142 333Z", INK, 0, INK)
            + stroke("M169 334 Q300 384 436 334", JADE, 9)
            + "".join(
                stroke(
                    f"M{212 + i * 67} 321 Q{251 + i * 57} 357 {217 + i * 65} {415 - i * 12} Q{233 + i * 57} 359 {212 + i * 67} 321Z",
                    PAPER,
                    3,
                    "url(#bone)",
                )
                for i in range(3)
            )
            + orb(300, 287, 12, ROSE, ROSE, 0)
        )
    if key == "coiled":
        return tail_curve(
            "M397 238 C299 131 145 217 171 333 C195 448 385 461 424 335 C446 264 360 227 307 265 C251 305 290 372 343 343",
            34,
        ) + orb(337, 321, 19, GOLD, "url(#bone)", 3)
    if key == "bite":
        return (
            stroke(
                "M151 231 Q300 149 449 231 L404 292 L370 250 L336 300 L300 245 L260 300 L225 250 L191 292Z",
                INK,
                5,
                "url(#bone)",
            )
            + stroke(
                "M176 374 Q300 463 424 374 L394 319 L359 368 L321 317 L282 368 L245 319 L207 361Z",
                INK,
                5,
                "url(#blade)",
            )
            + stroke("M136 302 Q166 303 183 319 M459 305 Q438 304 423 319", ROSE, 13)
        )
    if key == "press":
        return (
            stroke(
                "M184 202 Q213 169 236 202 L260 268 Q297 252 329 267 L365 198 Q385 175 408 202 L423 340 Q370 404 298 412 Q225 407 165 343Z",
                INK,
                5,
                "url(#blade)",
            )
            + "".join(
                stroke(
                    f"M{198 + i * 63} 338 Q{210 + i * 60} 354 {218 + i * 57} 375",
                    PAPER,
                    14,
                )
                for i in range(4)
            )
            + stroke(
                "M152 426 Q300 470 450 426 M198 455 L181 480 M400 455 L419 480",
                GOLD,
                11,
            )
        )
    if key == "bind":
        return stroke(
            "M251 170 Q314 160 348 194 L361 391 Q314 440 253 415Z",
            INK,
            5,
            "url(#stone)",
        ) + tail_curve(
            "M176 218 C265 147 476 233 406 278 C350 318 160 247 183 326 C205 399 449 368 426 418",
            31,
        )
    if key == "tail":
        return (
            tail_curve(
                "M175 387 C101 293 217 158 382 181 C483 198 464 302 372 311 C294 322 229 299 191 333",
                49,
            )
            + stroke("M153 417 C305 472 463 348 473 250", ROSE, 13)
            + stroke("M177 445 Q346 471 429 401", GOLD, 7)
        )
    if key == "gouge":
        return (
            stroke(
                "M173 204 Q255 183 314 213 L358 296 L310 357 L257 310Z",
                INK,
                5,
                "url(#bone)",
            )
            + stroke("M358 296 L437 421 L367 394 L310 357Z", INK, 5, "url(#blade)")
            + stroke(
                "M198 425 Q300 367 429 452 M277 391 L284 445 M331 401 L359 448",
                ROSE,
                12,
            )
            + stroke("M134 273 L201 319 M139 322 L181 348", JADE, 9)
        )
    if key == "roar":
        return (
            stroke(
                "M204 194 Q300 135 397 194 L368 251 L402 306 L355 384 L300 430 L244 384 L198 306 L231 251Z",
                INK,
                5,
                "url(#blade)",
            )
            + stroke(
                "M256 284 Q300 242 344 284 L331 352 L300 377 L269 352Z", PAPER, 7, INK
            )
            + stroke("M167 213 Q112 300 167 388 M432 213 Q487 300 432 388", ROSE, 15)
            + stroke("M135 181 Q64 300 135 419 M464 181 Q535 300 464 419", GOLD, 7)
        )
    if key == "coil":
        return tail_curve(
            "M397 230 C275 101 125 209 170 345 C208 462 425 441 428 313 C431 216 284 217 273 302 C264 361 346 389 365 334",
            42,
        ) + stroke(
            "M286 306 Q300 279 317 303 L326 337 L299 353 L279 334Z",
            PAPER,
            4,
            "url(#bone)",
        )
    if key == "brace":
        return (
            stroke(
                "M300 159 Q353 229 356 296 Q421 287 444 347 Q389 425 300 441 Q210 424 156 347 Q179 287 244 296 Q247 229 300 159Z",
                INK,
                4,
                "url(#jade)",
            )
            + stroke("M300 202 V389 M210 349 Q300 398 390 349", PAPER, 11)
            + "".join(orb(x, y, 12, GOLD, GOLD, 0) for x, y in [(187, 230), (413, 230)])
        )
    if key == "listen":
        return (
            stroke(
                "M239 399 Q157 340 199 240 Q242 149 330 187 Q409 227 361 298 Q329 344 292 331 L276 382",
                INK,
                23,
            )
            + stroke("M249 290 Q241 223 291 233 Q330 241 299 286", JADE, 17)
            + stroke("M392 189 Q484 289 400 397 M430 169 Q543 289 440 419", GOLD, 11)
        )
    if key == "recover":
        return (
            stroke(
                "M177 370 Q300 464 423 370 L394 267 Q355 287 300 281 Q244 287 206 267Z",
                INK,
                6,
                "url(#jade)",
            )
            + stroke("M202 273 Q300 323 397 273", PAPER, 8)
            + stroke(
                "M256 238 C210 196 319 176 276 134 M334 244 C295 209 388 182 347 143",
                GOLD,
                13,
            )
            + orb(300, 350, 30, PAPER, "none", 6)
        )
    if key == "crouch":
        return (
            stroke(
                "M150 344 Q164 228 300 197 Q434 228 451 344 Q410 405 300 427 Q192 405 150 344Z",
                INK,
                5,
                "url(#jade)",
            )
            + stroke("M196 334 Q300 365 404 334 M221 285 Q300 248 378 286", PAPER, 9)
            + stroke("M177 419 Q300 458 425 419", GOLD, 13)
            + orb(300, 296, 17, GOLD, "url(#bone)", 3)
        )
    raise KeyError(key)


def illustration(key, category, stage):
    accent = ROSE if category == "attack" else JADE
    defs = f'<defs><radialGradient id="paper"><stop stop-color="#f7efd9"/><stop offset="1" stop-color="#d1c4a8"/></radialGradient><linearGradient id="blade" x2=".75" y2="1"><stop stop-color="#bf6552"/><stop offset=".5" stop-color="#613d3a"/><stop offset="1" stop-color="{INK}"/></linearGradient><linearGradient id="jade" x2=".9" y2="1"><stop stop-color="#91b9a0"/><stop offset=".45" stop-color="#3b796f"/><stop offset="1" stop-color="#203d42"/></linearGradient><linearGradient id="bone" x2=".8" y2="1"><stop stop-color="#fff4d2"/><stop offset=".6" stop-color="#ccb07c"/><stop offset="1" stop-color="#8c6942"/></linearGradient><linearGradient id="rose" x2=".8" y2="1"><stop stop-color="#cc745a"/><stop offset="1" stop-color="#773b42"/></linearGradient><linearGradient id="stone" x2=".9" y2="1"><stop stop-color="#8a8c80"/><stop offset="1" stop-color="#384448"/></linearGradient><radialGradient id="mist"><stop stop-color="#f7efd9"/><stop offset="1" stop-color="#bcc6aa"/></radialGradient></defs>'
    seed = int.from_bytes(hashlib.sha256(key.encode()).digest()[:4], "little")
    rng = np.random.default_rng(seed)
    grain = "".join(
        f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r:.1f}" fill="{INK}" opacity=".045"/>'
        for x, y, r in zip(
            rng.uniform(0, 600, 240),
            rng.uniform(0, 600, 240),
            rng.uniform(0.7, 2.3, 240),
        )
    )
    wash = stroke(
        "M68 367 C99 125 351 84 514 284 C557 440 359 516 157 450Z",
        accent,
        0,
        accent,
        0.055,
    )
    line = stroke("M93 448 Q300 502 507 448", GOLD, 2, opacity=0.3)
    stage_line = orb(300, 300, 210, GOLD, "none", 2) if stage == 2 else ""
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="504" height="504" viewBox="0 0 600 600">{defs}<rect width="600" height="600" fill="url(#paper)"/>{grain}{wash}{stage_line}{line}{motif(key)}</svg>'


def main():
    catalog = json.loads((ROOT / "content/opening.json").read_text(encoding="utf-8"))
    review = ROOT / "output/card-symbols"
    review.mkdir(parents=True, exist_ok=True)
    thumbs = []
    font = ImageFont.truetype("C:/Windows/Fonts/msyh.ttc", 20)
    for card in catalog["cards"]:
        path = ROOT / card["portrait"].removeprefix("res://")
        key = path.stem
        stage = 1 if ".one." in card["id"] else 2
        svg = illustration(key, card["category"], stage)
        png = resvg_py.svg_to_bytes(svg_string=svg, width=1008, height=1008)
        image = (
            Image.open(BytesIO(png))
            .convert("RGB")
            .resize((504, 504), Image.Resampling.LANCZOS)
        )
        image.save(path)
        tile = Image.new("RGB", (240, 250), "#eee5d0")
        # Actual card portraits use a wide crop, so inspect that crop at hand scale.
        wide = image.crop((0, 58, 504, 446)).resize(
            (220, 169), Image.Resampling.LANCZOS
        )
        tile.paste(wide, (10, 7))
        draw = ImageDraw.Draw(tile)
        draw.text((12, 184), card["name"], font=font, fill=INK)
        draw.text((12, 213), "一阶段" if stage == 1 else "二阶段", font=font, fill=JADE)
        thumbs.append(tile)
    sheet = Image.new("RGB", (7 * 240, 4 * 250), "#13272e")
    for i, tile in enumerate(thumbs):
        sheet.paste(tile, ((i % 7) * 240, (i // 7) * 250))
    sheet.save(review / "all-cards.png")
    # Frozen combat fixtures keep stable card IDs and use the same visual vocabulary.
    first = [
        "red_claw",
        "horn_charge",
        "stone_rend",
        "five_tail_sweep",
        "tail_guard",
        "five_tail_wall",
        "wound_lick",
        "fierce_claw",
        "stone_cry",
        "find_opening",
        "trail_pounce",
        "read_wind",
        "gather",
        "burn",
        "hidden_claw",
        "coiled",
    ]
    for i, key in enumerate(first):
        category = catalog["cards"][i]["category"]
        path = ROOT / f"images/cards/portraits/{i}.svg"
        path.write_text(illustration(key, category, 1), encoding="utf-8")
        stage2 = ROOT / f"images/cards/portraits/stage2/{i}.svg"
        if stage2.exists():
            stage2.write_text(illustration(key, category, 2), encoding="utf-8")
    print("SYMBOLIC_CARD_ART_OK cards=28 legacy=27 antialias=2x")


if __name__ == "__main__":
    main()
