"use strict";
// Side views of rail vehicles, used as the pictures of locomotives and wagons. They are drawings of
// kinds of vehicles, not of exact models, with colors chosen by the user. They follow the side
// views on type sheets: true proportions (12 units are a metre, long vehicles are shortened),
// no outlines, and the two halves of a vehicle differ as on the real ones.

/// kind: [name, length, colors at first, function that draws it]
const DRAWINGS = (() => {
  const RAIL = 59, FRAME = "#6a6f71", DARK = "#44494b", GLASS = "#12181a", METAL = "#a9adad", ROOF = "#8a8d8c", LAMP = "#f2e2ae", BLACK = "#000", WHITE = "#fff";
  const see = o => o < 1 ? ` opacity="${o}"` : "";
  const box = (x, y, w, h, fill, o = 1) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${fill}"${see(o)}/>`;
  const area = (d, fill, o = 1) => `<path d="${d}" fill="${fill}"${see(o)}/>`;
  const line = (d, color = METAL, width = .8, o = 1) => `<path d="${d}" fill="none" stroke="${color}" stroke-width="${width}"${see(o)}/>`;
  const disc = (x, y, r, fill, o = 1) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${fill}"${see(o)}/>`;
  const ring = (x, y, r, color, width) => `<circle cx="${x}" cy="${y}" r="${r}" fill="none" stroke="${color}" stroke-width="${width}"/>`;
  const each = (list, f) => list.map(f).join("");
  const row = (from, n, step) => Array.from({length:n}, (_, i) => from + i * step);
  const flip = (l, s) => `<g transform="matrix(-1 0 0 1 ${l} 0)">${s}</g>`;
  const ends = (l, s) => s + flip(l, s);

  // --- running gear
  const wheel = (x, r = 6.2) => disc(x, RAIL - r, r, METAL) + disc(x, RAIL - r, r - 1.3, DARK) + disc(x, RAIL - r, 1.7, METAL);
  /// A bogie with wheels at these places; the frame is over them
  const bogie = (...axles) => {
    const from = axles[0], to = axles[axles.length - 1];
    return each(axles, x => wheel(x)) + area(`M${from - 8} 46H${to + 8}V49.5H${to + 4}V51H${from - 4}V49.5H${from - 8}Z`, FRAME)
      + each(axles, x => box(x - 2.8, 50, 5.6, 5, FRAME) + box(x - 1.2, 51.6, 2.4, 2.2, METAL))
      + each(axles.slice(1), (x, i) => { const m = (x + axles[i]) / 2; return area(`M${m - 6} 51H${m + 6}L${m + 3} 54.5H${m - 3}Z`, FRAME) + line(`M${m - 5} 48H${m + 5}M${m - 4} 49.6H${m + 4}`, BLACK, .7, .45); });
  };
  /// An axle without a bogie, on a leaf spring
  const axle = (x, r = 6.2) => wheel(x, r) + area(`M${x - 4} 45H${x + 4}V54H${x - 4}Z`, FRAME) + line(`M${x - 13} 47Q${x} 51.5 ${x + 13} 47`, METAL, 1.3) + box(x - 1.3, 51, 2.6, 2.4, METAL);
  const buffers = l => ends(l, box(0, 43.6, 1.7, 7.2, METAL) + box(1.7, 46, 5, 2.4, FRAME) + box(6.4, 43.6, 2.4, 7, DARK));
  const plough = l => ends(l, area("M7 50.5H14L12.5 56.5H8.5Z", FRAME));
  const steps = (x, w = 6) => line(`M${x} 46V55M${x + w} 46V55`, METAL, .7) + box(x, 50, w, 1, METAL) + box(x, 54.5, w, 1, METAL);
  const chest = (x, w, h = 8) => box(x, 47, w, h, FRAME) + each(row(x + 5, Math.max(0, Math.floor((w - 3) / 7)), 7), v => box(v, 48, .7, h - 2, BLACK, .4));
  const reservoir = (x, w) => `<rect x="${x}" y="48" width="${w}" height="5" rx="2.5" fill="${METAL}"/>` + box(x + 4, 47, 1.2, 7, DARK) + box(x + w - 5.2, 47, 1.2, 7, DARK);

  // --- bodies
  let clips = 0;
  /// The body in its color; what is painted on it is cut to its shape
  const body = (d, color, paint) => { const id = `c${++clips}`; return `<clipPath id="${id}"><path d="${d}"/></clipPath>` + area(d, color) + `<g clip-path="url(#${id})">${paint}</g>`; };
  /// Light from above: the side gets darker at the bottom
  const shade = (l, top, bottom) => box(0, top, l, 1, WHITE, .3) + box(0, bottom - 5, l, 5, BLACK, .16) + box(0, bottom - 1.2, l, 1.2, BLACK, .3);
  const pane = (x, y, w, h) => box(x, y, w, h, METAL) + box(x + .8, y + .8, w - 1.6, h - 1.6, GLASS);
  /// A window with an upper part that opens
  const window2 = (x, y, w, h) => pane(x, y, w, h) + box(x, y + h * .36, w, .8, METAL);
  const seam = (x, y, h) => box(x, y, .7, h, BLACK, .38);
  const louvre = (x, y, w, h) => box(x, y, w, h, BLACK, .42) + each(row(y + 1.2, Math.floor((h - .6) / 1.8), 1.8), v => box(x + .7, v, w - 1.4, .7, WHITE, .34));
  const mesh = (x, y, w, h) => box(x, y, w, h, DARK) + each(row(x + 1.5, Math.floor((w - 1) / 2), 2), v => box(v, y + .7, .7, h - 1.4, METAL, .6));
  const door = (x, y, h, w = 8) => line(`M${x} ${y + h}V${y}H${x + w}V${y + h}`, BLACK, .8, .45) + pane(x + 1.6, y + 2, w - 3.2, 8) + line(`M${x - 1.6} ${y + 6}V${y + h - 1}M${x + w + 1.6} ${y + 6}V${y + h - 1}`, METAL, .8);
  const lamp = (x, y) => box(x, y, 2, 2.6, LAMP);
  const rail = (d) => line(d, METAL, .75);

  // --- roof
  const feet = (x, y) => box(x - 7, y - 2, 2, 2.4, METAL) + box(x + 5, y - 2, 2, 2.4, METAL);
  const diamond = (x, y, up) => feet(x, y) + (up ? line(`M${x - 6} ${y - 2}L${x - 12} ${y - 5.6}L${x} ${y - 10}L${x + 12} ${y - 5.6}L${x + 6} ${y - 2}M${x - 6} ${y - 2}H${x + 6}`, METAL, .9) + line(`M${x - 6} ${y - 10}H${x + 6}`, METAL, 1.3)
    : line(`M${x - 13} ${y - 2.4}H${x + 13}M${x - 10} ${y - 3.8}H${x + 10}`, METAL, 1));
  const arm = (x, y, up) => feet(x, y) + (up ? line(`M${x + 6} ${y - 2}L${x - 9} ${y - 5}L${x + 4} ${y - 10}M${x + 6} ${y - 2}H${x - 6}`, METAL, 1) + line(`M${x - 2} ${y - 10}H${x + 10}`, METAL, 1.3)
    : line(`M${x - 10} ${y - 2.4}H${x + 8}M${x - 8} ${y - 3.6}H${x + 3}`, METAL, 1));
  const wire = (from, to, y) => line(`M${from} ${y - 2}H${to}`, METAL, .7) + each(row(from + 4, Math.floor((to - from) / 14), 14), x => box(x, y - 2, 1.4, 2.2, METAL));

  // --- steam locomotives, chimney on the left
  const driver = (x, r, color) => ring(x, RAIL - r, r - .7, METAL, 1.4) + ring(x, RAIL - r, r - 2, color, 1.3) + each(row(0, 6, 30), g => line(`M${x - r + 2} ${RAIL - r}H${x + r - 2}`, color, .9).replace("/>", ` transform="rotate(${g + 8} ${x} ${RAIL - r})"/>`)) + disc(x, RAIL - r, 2.4, color);
  const boiler = (from, to, top, bottom, color, bands) => { const h = bottom - top; return box(from + 5, bottom, 12, 42 - bottom, DARK) + box(from, top, to - from, h, color) + box(from, top + h * .12, to - from, h * .16, WHITE, .2) + box(from, bottom - h * .34, to - from, h * .34, BLACK, .28) + each(bands, x => box(x, top, .9, h, BLACK, .4)); };
  const chimney = (x, top, h) => area(`M${x - 3.4} ${top + 1}V${top - h + 2}H${x - 4.6}V${top - h}H${x + 4.6}V${top - h + 2}H${x + 3.4}V${top + 1}Z`, DARK) + box(x - 4.6, top - h, 9.2, .8, METAL, .7);
  const dome = (x, top, w, h, color) => area(`M${x - w / 2} ${top + 1}V${top - h + 3}Q${x - w / 2} ${top - h} ${x - w / 2 + 3} ${top - h}H${x + w / 2 - 3}Q${x + w / 2} ${top - h} ${x + w / 2} ${top - h + 3}V${top + 1}Z`, color) + box(x - w / 2 + 2, top - h + 1, w * .3, h, WHITE, .16);
  /// Cylinder, rods and valve gear of the coupled wheels
  const motion = (cylinder, axles, r, main, color) => {
    const y = RAIL - r + 2.6, far = axles[main];
    return box(cylinder - 8, 44.5, 16, 8.5, color) + box(cylinder - 9, 45.5, 1.4, 6.5, METAL) + box(cylinder + 7.6, 45.5, 1.4, 6.5, METAL) + box(cylinder - 6, 40.6, 12, 4, color) + box(cylinder - 8, 44.5, 16, .8, WHITE, .2)
      + line(`M${cylinder + 9} 48.6H${cylinder + 22}`, METAL, 1) + box(cylinder + 19, 47, 4, 3.4, METAL) + line(`M${cylinder + 21} 48.6L${far} ${y}`, "#c3c6c5", 1.7) + line(`M${axles[0]} ${y}H${axles[axles.length - 1]}`, "#c3c6c5", 1.7)
      + line(`M${cylinder + 6} 43H${cylinder + 24}L${cylinder + 28} 48L${far} ${y - 4}`, METAL, .8) + each(axles, x => disc(x, y, 1.5, METAL));
  };
  const cab = (from, to, top, color) => box(from, top, to - from, 44 - top, color) + area(`M${from - 3} ${top + .6}Q${(from + to) / 2} ${top - 4.4} ${to + 4} ${top + .6}V${top + 1.8}H${from - 3}Z`, DARK) + line(`M${from - 3} ${top + 1.4}H${to + 4}`, METAL, .7);
  const coal = (from, to, y) => { const at = f => (from + (to - from) * f).toFixed(1); return area(`M${from} ${y + 1}L${at(.12)} ${y - 2.4}L${at(.3)} ${y - 2}L${at(.45)} ${y - 4.4}L${at(.7)} ${y - 3.4}L${at(.9)} ${y - 1.6}L${to} ${y + 1}Z`, "#2c2f30"); };
  const tender = (from, to, a, b, top = 21) => coal(from + 6, to - 16, top) + box(from, top, to - from, 42 - top, a) + box(from, top, to - from, .9, WHITE, .3) + box(from, 36, to - from, 6, BLACK, .2) + each(row(from + 12, Math.floor((to - from - 8) / 14), 14), x => seam(x, top + 1, 41 - top)) + box(from - 1, 42, to - from + 2, 3, b) + rail(`M${to - 4} 40V24M${from + 3} 41V25`);
  const front = b => box(8, 41.5, 3, 7, b) + lamp(9, 38.4);

  const names = {
    tank:say("Steam tank locomotive, small", "Parní lokomotiva, malá tendrová", "Kleine Tenderlok"), bigtank:say("Steam tank locomotive, large", "Parní lokomotiva, velká tendrová", "Große Tenderlok"),
    goods:say("Steam locomotive for goods trains", "Parní lokomotiva, nákladní", "Dampflok für Güterzüge"), express:say("Steam locomotive for express trains", "Parní lokomotiva, rychlíková", "Dampflok für Schnellzüge"),
    shunter:say("Diesel shunter with two axles", "Motorová posunovací lokomotiva, dvounápravová", "Zweiachsige Rangierlok"), rods:say("Diesel shunter with rods", "Motorová posunovací lokomotiva se spojnicemi", "Rangierlok mit Kuppelstangen"),
    hood:say("Diesel locomotive, cab near one end", "Motorová lokomotiva, kabina u konce", "Diesellok, Führerhaus am Ende"), middle:say("Diesel locomotive, cab in the middle", "Motorová lokomotiva, kabina uprostřed", "Diesellok mit Mittelführerhaus"),
    rounded:say("Diesel locomotive, rounded ends", "Motorová lokomotiva, oblá čela", "Diesellok mit runden Stirnseiten"), glasses:say("Diesel locomotive, slanted windows", "Motorová lokomotiva, šikmá čelní okna", "Diesellok mit schrägen Fenstern"),
    heavy:say("Diesel locomotive with six axles", "Motorová lokomotiva, šestinápravová", "Sechsachsige Diesellok"), american:say("Diesel locomotive, American", "Motorová lokomotiva, americká", "Diesellok, amerikanisch"),
    crocodile:say("Electric locomotive with two hoods", "Elektrická lokomotiva s představky", "Elektrolok mit Vorbauten"), classic:say("Electric locomotive, older", "Elektrická lokomotiva, starší", "Elektrolok, ältere Bauart"),
    curved:say("Electric locomotive, curved front", "Elektrická lokomotiva, prohnuté čelo", "Elektrolok mit gewölbter Front"), ribbed:say("Electric locomotive, ribbed sides", "Elektrická lokomotiva, prolisované bočnice", "Elektrolok mit Sicken"),
    six:say("Electric locomotive with six axles", "Elektrická lokomotiva, šestinápravová", "Sechsachsige Elektrolok"), modern:say("Electric locomotive, modern", "Elektrická lokomotiva, moderní", "Elektrolok, modern"), fast:say("Electric locomotive, streamlined", "Elektrická lokomotiva, aerodynamická", "Elektrolok, stromlinienförmig"),
    railbus:say("Railcar with two axles", "Motorový vůz, dvounápravový", "Zweiachsiger Triebwagen"), tower:say("Railcar with a cab on the roof", "Motorový vůz s věžičkou", "Triebwagen mit Führerstand auf dem Dach"), railcar:say("Railcar", "Motorový vůz", "Triebwagen"),
    unit:say("Low-floor multiple unit", "Nízkopodlažní jednotka", "Niederflurtriebzug"), double:say("Double-deck multiple unit", "Patrová jednotka", "Doppelstocktriebzug"), highspeed:say("High-speed train", "Vysokorychlostní jednotka", "Hochgeschwindigkeitszug"),
    trolley:say("Track maintenance vehicle", "Vozík pro údržbu trati", "Gleiskraftwagen"),
    oldcoach:say("Coach with two axles", "Osobní vůz, dvounápravový", "Zweiachsiger Personenwagen"), coach:say("Coach, older", "Osobní vůz, starší", "Personenwagen, älter"),
    newcoach:say("Coach, modern", "Osobní vůz, moderní", "Personenwagen, modern"), twolevel:say("Double-deck coach", "Patrový vůz", "Doppelstockwagen"),
    baggage:say("Baggage van", "Zavazadlový vůz", "Gepäckwagen"), guards:say("Brake van", "Služební vůz s plošinou", "Güterzugbegleitwagen"),
    boxcar:say("Covered goods wagon", "Krytý nákladní vůz", "Gedeckter Güterwagen"), opencar:say("Open goods wagon", "Otevřený nákladní vůz", "Offener Güterwagen"), tankcar:say("Tank wagon", "Cisternový vůz", "Kesselwagen"),
  };
  const kinds = {
    // --- steam
    tank:[122, ["#3f4446", "#a8322b"], (l, a, b) => box(10, 42, 103, 3, b) + each([37, 57, 77], x => driver(x, 7.6, b)) + boiler(14, 82, 20, 35, a, [30, 46, 62]) + box(14, 20, 15, 15, BLACK, .25) + area("M14 22Q11 27.5 14 33Z", METAL)
      + chimney(21, 20, 13) + dome(40, 20, 10, 7, a) + dome(56, 20, 8, 5, a) + box(33, 26, 47, 16, a) + box(33, 26, 47, .9, WHITE, .3) + box(33, 37, 47, 5, BLACK, .2) + seam(49, 27, 15) + seam(65, 27, 15) + cab(80, 106, 12, a) + pane(85, 17, 8, 9) + pane(96, 17, 7, 9) + coal(106, 113, 27) + box(106, 26, 7, 16, a) + rail("M93.5 41V29M95.5 41V29")
      + box(11, 40.8, 24, 1.2, METAL) + motion(20, [37, 57, 77], 7.6, 1, a) + steps(98) + front(b) + buffers(l)],
    bigtank:[196, ["#3f4446", "#a8322b"], (l, a, b) => box(10, 42, 177, 3, b) + each([62, 82, 102, 122], x => driver(x, 9, b)) + wheel(24, 5.2) + wheel(40, 5.2) + wheel(150, 5.2) + wheel(168, 5.2) + boiler(14, 132, 16, 33, a, [34, 56, 78, 100]) + box(14, 16, 20, 17, BLACK, .25) + area("M14 18Q10.5 24.5 14 31Z", METAL)
      + chimney(24, 16, 10) + dome(50, 16, 14, 6, a) + dome(76, 16, 9, 5, a) + dome(93, 16, 9, 5, a) + box(66, 24, 66, 18, a) + box(66, 24, 66, .9, WHITE, .3) + box(66, 37, 66, 5, BLACK, .2) + each([82, 99, 116], x => seam(x, 25, 17)) + cab(132, 160, 9, a) + window2(136, 14, 9, 10) + window2(148, 14, 9, 10) + coal(161, 185, 20) + box(160, 19, 26, 23, a) + box(160, 19, 26, .9, WHITE, .3) + seam(173, 20, 22)
      + box(13, 16, 13, 17, a) + box(13, 16, 13, .9, WHITE, .35) + box(11, 37, 55, 1.3, METAL) + motion(38, [62, 82, 102, 122], 9, 1, a) + steps(140) + front(b) + buffers(l)],
    goods:[262, ["#3f4446", "#a8322b"], (l, a, b) => box(10, 42, 146, 3, b) + wheel(26, 5.2) + each([50, 68, 86, 104, 122], x => driver(x, 8.2, b)) + boiler(14, 124, 15, 32, a, [36, 58, 80, 100]) + box(14, 15, 22, 17, BLACK, .25) + area("M14 17Q10.5 23.5 14 30Z", METAL)
      + chimney(25, 15, 9) + dome(48, 15, 13, 6, a) + dome(69, 15, 10, 5, a) + dome(88, 15, 13, 6, a) + area("M100 32H126V42H106Z", a) + cab(124, 156, 8, a) + window2(129, 13, 10, 10) + window2(142, 13, 10, 10) + box(11, 36, 114, 1.3, METAL) + rail("M34 21H122")
      + box(74, 37.4, 14, 5, a) + motion(38, [50, 68, 86, 104, 122], 8.2, 2, a) + steps(146) + tender(168, 252, a, b) + bogie(184, 202) + bogie(222, 240) + front(b) + buffers(l)],
    express:[276, ["#2f5a46", "#a8322b"], (l, a, b) => box(10, 42, 158, 3, b) + wheel(25, 5.8) + wheel(47, 5.8) + each([75, 99, 123], x => driver(x, 11.4, b)) + wheel(150, 6.6) + boiler(14, 134, 14, 32, a, [40, 62, 84, 106]) + box(14, 14, 26, 18, BLACK, .35) + area("M14 16Q10.5 23 14 30Z", METAL)
      + chimney(27, 14, 8) + dome(56, 14, 14, 5.4, a) + dome(82, 14, 12, 5, a) + area("M112 32H136V42H118Z", a) + cab(134, 168, 7.5, a) + window2(140, 12.5, 11, 10) + window2(154, 12.5, 10, 10) + box(38, 34, 98, 1.3, METAL) + box(38, 35.3, 98, 2, b)
      + box(14, 14, 20, 21, a) + box(14, 14, 20, 1, WHITE, .35) + box(16, 27, 16, .8, METAL) + motion(36, [75, 99, 123], 11.4, 1, a) + steps(158) + tender(180, 266, a, b, 18) + bogie(196, 215) + bogie(234, 253) + front(b) + buffers(l)],
    // --- diesel
    shunter:[86, ["#c9772a", "#3a3d3f"], (l, a, b) => axle(25) + axle(61) + box(8, 41.5, 70, 5, b) + body("M10 42V26L12 24H46V13H72V42Z", a, shade(l, 24, 42) + box(46, 13, 27, 1, WHITE, .3)) + box(43, 11, 32, 2.4, ROOF) + pane(50, 16, 8, 11) + pane(61, 16, 8, 11) + seam(59.4, 28, 14)
      + louvre(14, 28, 11, 10) + seam(27, 25, 17) + louvre(29, 28, 11, 10) + box(17, 17, 2.6, 7, DARK) + rail("M9 42V30M44 24V21H12") + chest(37, 12, 6) + lamp(9.4, 33) + steps(72) + buffers(l)],
    rods:[128, ["#a93a2c", "#e0c25a"], (l, a, b) => each([34, 57, 94], x => driver(x, 7.4, a)) + box(8, 42, 112, 4, DARK) + body("M10 42V27Q10 24 13 24H62V12H88V23H115Q118 23 118 26V42Z", a, box(0, 35, l, 3, b) + shade(l, 24, 42) + box(62, 12, 27, 1, WHITE, .3)) + box(59, 10, 32, 2.4, ROOF) + pane(65, 15, 9, 11) + pane(77, 15, 8, 11)
      + mesh(13, 27, 9, 7) + seam(25, 25, 17) + louvre(28, 27, 12, 7) + louvre(43, 27, 12, 7) + seam(57.5, 25, 17) + louvre(92, 26, 10, 8) + seam(105, 24, 18) + box(33, 20.5, 8, 3.6, DARK) + rail("M9 42V30H60M119 42V30H90M12 24V21M116 23V20") + disc(76, 50.5, 4, METAL) + disc(76, 50.5, 2.6, a) + line("M34 54H94", "#c3c6c5", 1.7) + each([34, 57, 76, 94], x => disc(x, 54, 1.4, METAL)) + lamp(10, 31) + lamp(116, 31) + buffers(l)],
    hood:[164, ["#a93a2c", "#e0c25a"], (l, a, b) => bogie(27, 56) + bogie(108, 137) + chest(68, 28) + box(8, 41, 148, 4.4, DARK) + body("M12 41V23H34V11H62V20H150L152 23V41Z", a, box(0, 33, l, 3.4, b) + shade(l, 20, 41) + box(34, 11, 28, 1, WHITE, .3)) + box(31, 9, 34, 2.4, ROOF) + pane(38, 14, 9, 11) + pane(50, 14, 9, 11)
      + louvre(15, 25, 15, 7) + each([65, 79, 93, 107, 121], x => seam(x, 21, 20)) + louvre(67, 23, 10, 8) + louvre(81, 23, 10, 8) + louvre(95, 23, 10, 8) + mesh(124, 22, 23, 11) + box(100, 15, 11, 5, DARK) + box(84, 17.6, 9, 2.4, ROOF) + rail("M9 41V29M9 29H33M155 41V29M64 29H155" + row(76, 6, 14).map(x => `M${x} 41V29`).join("")) + lamp(12.4, 37) + lamp(149.6, 37) + steps(10) + flip(l, steps(10)) + buffers(l)],
    middle:[156, ["#8c2f33", "#cfc7b4"], (l, a, b) => bogie(26, 52) + bogie(104, 130) + chest(64, 14) + reservoir(80, 14) + box(8, 41, 140, 4.4, DARK) + body("M11 41V25L14 22H66V10.5H91V21H142L145 24V41Z", a, box(0, 36, l, 5, b) + shade(l, 22, 41) + box(66, 10.5, 25, 1, WHITE, .3)) + box(63, 8.6, 31, 2.4, ROOF) + pane(69, 13.5, 8, 11) + pane(80, 13.5, 8, 11)
      + mesh(14, 24, 13, 10) + seam(30, 23, 18) + louvre(33, 25, 13, 8) + seam(48, 23, 18) + louvre(50, 25, 13, 8) + louvre(96, 24, 18, 6) + seam(117, 22, 19) + louvre(121, 24, 9, 9) + box(40, 17, 12, 5, DARK) + box(104, 18.4, 8, 2.6, ROOF) + rail("M9 41V29H65M147 41V29H92M23 41V29M44 41V29M112 41V29M133 41V29") + lamp(11.4, 31) + lamp(142.6, 31) + buffers(l)],
    rounded:[196, ["#a5342b", "#ddd3b6"], (l, a, b) => bogie(32, 60) + bogie(136, 164) + chest(74, 30) + reservoir(107, 16) + body("M7 46V31Q8 27 12 26L17 15Q19 11 26 11H170Q177 11 179 15L184 26Q188 27 189 31V46Z", a, box(0, 33, l, 4.6, b) + box(0, 10, l, 3.6, ROOF) + shade(l, 13.6, 46))
      + ends(l, area("M14 25L18.6 16H26V25Z", METAL) + area("M15.6 24.2L19.2 16.8H25.2V24.2Z", GLASS) + pane(28, 16, 7, 9)) + door(38, 16, 29) + door(150, 16, 29) + each([60, 74, 88], x => ring(x, 21, 4, METAL, 1) + disc(x, 21, 3.5, GLASS)) + louvre(98, 16, 22, 11) + mesh(124, 16, 21, 11) + seam(95, 14, 31) + seam(122, 14, 31) + box(66, 8, 20, 3, ROOF) + box(104, 7, 9, 4, DARK) + box(128, 8.4, 16, 2.6, DARK)
      + ends(l, lamp(8.6, 38.6) + steps(39)) + plough(l) + buffers(l)],
    glasses:[200, ["#2f6086", "#d9b441"], (l, a, b) => bogie(32, 61) + bogie(139, 168) + chest(76, 34, 9) + reservoir(113, 14) + body("M7 46V31L13 27L8 12Q9 10 12 10H188Q191 10 192 12L187 27L193 31V46Z", a, box(0, 34, l, 4, b) + box(0, 9, l, 3.4, ROOF) + shade(l, 12.4, 46))
      + ends(l, area("M13 25L10 15H21V25Z", METAL) + area("M14 24.2L11.2 15.8H20.2V24.2Z", GLASS) + pane(23, 15, 8, 10)) + door(36, 15, 30) + door(156, 15, 30) + mesh(52, 15, 25, 13) + seam(50, 13, 32) + seam(79, 13, 32) + pane(84, 16, 10, 8) + pane(98, 16, 10, 8) + pane(112, 16, 10, 8) + louvre(128, 15, 20, 13) + seam(125, 13, 32) + box(57, 7, 15, 3, DARK) + box(94, 7.6, 24, 2.6, ROOF) + box(101, 5.6, 7, 3, DARK)
      + ends(l, lamp(8.6, 39) + steps(37)) + plough(l) + buffers(l)],
    heavy:[212, ["#8e3a2c", "#d8b54a"], (l, a, b) => bogie(25, 45, 65) + bogie(147, 167, 187) + chest(80, 52, 9) + body("M7 46V13Q8 10 12 10H200Q204 10 205 13V46Z", a, box(0, 36, l, 4, b) + box(0, 9, l, 3.6, ROOF) + shade(l, 12.6, 46))
      + ends(l, pane(8.6, 15, 6, 11) + pane(19, 15, 9, 11)) + door(33, 15, 30) + door(171, 15, 30) + louvre(50, 15, 18, 9) + louvre(71, 15, 18, 9) + each([94, 107], x => pane(x, 16, 8, 8)) + louvre(122, 15, 14, 17) + mesh(139, 15, 25, 17) + seam(92, 13, 32) + seam(119, 13, 32) + box(74, 5.4, 11, 4, DARK) + box(128, 7, 34, 2.4, DARK) + each([136, 154], x => box(x - 6, 5.8, 12, 1.4, METAL))
      + ends(l, lamp(8, 29.6) + steps(34)) + plough(l) + buffers(l)],
    american:[236, ["#3c5f8a", "#d9b441"], (l, a, b) => bogie(32, 52, 72) + bogie(164, 184, 204) + area("M84 45H152L147 55.5H89Z", FRAME) + box(88, 46.5, 60, .8, BLACK, .4) + box(4, 41.6, 228, 3.8, DARK) + body("M12 42V27L16 24H28V11.5L31 9.5H60V14H219L222 17V42Z", a, area("M12 42V34H60L70 29H222V34H74L64 42Z", b) + shade(l, 14, 42) + box(28, 9.5, 32, 1, WHITE, .3)) + pane(33, 13.5, 10, 10) + pane(46, 13.5, 10, 10)
      + each([62, 76, 90, 104, 118, 132, 146, 160], x => seam(x, 15, 27)) + louvre(64, 17, 10, 8) + each(row(78, 6, 14), x => box(x, 18, 9, 21, BLACK, .1) + box(x + 7, 27, 1.2, 3, METAL)) + mesh(166, 16, 34, 9) + seam(203, 15, 27) + louvre(206, 17, 12, 7) + each([172, 184, 196], x => box(x - 5, 11.6, 10, 2.4, DARK)) + box(110, 10, 10, 4, DARK) + box(78, 11.8, 20, 2.2, ROOF)
      + rail("M5 42V30M5 30H27M231 42V30M62 30H231" + row(70, 11, 14.6).map(x => `M${x.toFixed(1)} 42V30`).join("")) + lamp(28.6, 14) + lamp(220, 20) + steps(5) + flip(l, steps(5)) + box(0, 45, 5, 3.4, METAL) + box(l - 5, 45, 5, 3.4, METAL)],
    // --- electric
    crocodile:[212, ["#4a5f3c", "#8a6a3f"], (l, a, b) => diamond(88, 11, false) + diamond(124, 11, true) + wire(97, 116, 11) + each([48, 68, 144, 164], x => driver(x, 8.6, b)) + wheel(24, 5.4) + wheel(188, 5.4) + line("M34 53H68M144 53H178", "#c3c6c5", 1.7) + each([48, 68, 144, 164], x => disc(x, 53, 1.4, METAL)) + ends(l, disc(34, 51, 3.4, METAL) + disc(34, 51, 2, b)) + chest(84, 44)
      + ends(l, body("M9 44V28L13 25H66V44Z", a, shade(l, 25, 44)) + box(8, 42, 60, 3, DARK) + louvre(18, 29, 10, 10) + louvre(32, 29, 10, 10) + seam(30, 26, 17) + seam(45, 26, 17) + louvre(48, 29, 12, 10) + rail("M9 41V31M12 25V23H64") + lamp(10, 34)) + body("M70 45V14H142V45Z", a, shade(l, 14, 45)) + area("M67 14.6Q106 6.5 145 14.6V15.6H67Z", ROOF)
      + ends(l, pane(73, 18, 8, 11)) + door(84, 18, 26) + pane(98, 18, 10, 9) + pane(112, 18, 10, 9) + louvre(98, 31, 24, 9) + seam(125.5, 15, 30) + buffers(l)],
    classic:[190, ["#3b6b52", "#d8cba6"], (l, a, b) => diamond(48, 11, false) + diamond(142, 11, true) + wire(60, 128, 11) + bogie(30, 62) + bogie(128, 160) + chest(76, 22) + reservoir(101, 16) + body("M7 46V24Q8 12 18 11H172Q182 12 183 24V46Z", a, box(0, 33.5, l, 3.6, b) + box(0, 10, l, 3, ROOF) + shade(l, 13, 46))
      + ends(l, area("M9.6 25Q10.4 17 14 16H19V25Z", METAL) + area("M10.8 24.2Q11.6 17.6 14.6 16.8H18.2V24.2Z", GLASS) + pane(21.5, 16, 8, 9)) + door(33, 16, 29) + door(149, 16, 29) + each([50, 68], x => louvre(x, 16, 14, 10)) + each([88, 101, 114], x => window2(x, 16, 9, 9)) + louvre(129, 16, 14, 10) + seam(85.5, 13, 32) + seam(126, 13, 32) + box(88, 8, 14, 3, ROOF)
      + ends(l, lamp(8.6, 39) + steps(34)) + plough(l) + buffers(l)],
    curved:[190, ["#b9bfc0", "#a5342b"], (l, a, b) => diamond(50, 11.4, true) + diamond(140, 11.4, false) + wire(62, 126, 11.4) + bogie(30, 62) + bogie(128, 160) + chest(78, 34) + body("M7 46V33L13 27Q8 18 13 11H177Q182 18 177 27L183 33V46Z", a, box(0, 30, l, 16, b) + box(0, 10, l, 3, ROOF) + shade(l, 13, 46) + box(0, 29.4, l, .8, WHITE, .5))
      + ends(l, area("M13 25.4Q10.6 20 13.4 15.6H24V25.4Z", METAL) + area("M13.8 24.6Q11.8 20 14 16.4H23.2V24.6Z", GLASS)) + door(28, 15.6, 29.4) + door(154, 15.6, 29.4) + box(46, 16, 98, 8, GLASS) + each(row(58, 7, 12), x => box(x, 16, 1, 8, METAL)) + box(46, 15.4, 98, .8, METAL) + box(46, 24, 98, .8, METAL) + louvre(52, 34, 20, 7) + louvre(118, 34, 20, 7) + seam(80, 26, 19) + seam(112, 26, 19)
      + ends(l, lamp(9.4, 35) + steps(29)) + plough(l) + buffers(l)],
    ribbed:[196, ["#2f7470", "#d9c15a"], (l, a, b) => arm(46, 11, false) + arm(150, 11, true) + wire(58, 136, 11) + bogie(32, 64) + bogie(132, 164) + chest(78, 26, 9) + reservoir(107, 15) + body("M7 46V32L12 13L14 11H182L184 13L189 32V46Z", a, box(0, 37, l, 4, b) + box(0, 10, l, 2.8, ROOF) + shade(l, 12.8, 46))
      + ends(l, area("M10 29L13.4 15.4H22V29Z", METAL) + area("M11.2 28.2L14.2 16.2H21.2V28.2Z", GLASS)) + door(26, 15, 30) + door(162, 15, 30) + each(row(17.4, 9, 2.2), y => box(39, y, 118, .8, BLACK, .3) + box(39, y + .8, 118, .5, WHITE, .16)) + mesh(48, 13.4, 22, 3.6) + mesh(76, 13.4, 22, 3.6) + mesh(112, 13.4, 34, 3.6) + seam(73, 13, 32) + seam(109, 13, 32)
      + ends(l, lamp(8.6, 33) + steps(27)) + plough(l) + buffers(l)],
    six:[220, ["#6b3f35", "#d8cba6"], (l, a, b) => diamond(52, 11, true) + diamond(168, 11, false) + wire(64, 154, 11) + bogie(28, 48, 68) + bogie(152, 172, 192) + chest(84, 30) + reservoir(118, 16) + body("M7 46V27L10 12L12 10.6H208L210 12L213 27V46Z", a, box(0, 34, l, 3.4, b) + box(0, 10, l, 3, ROOF) + shade(l, 13, 46))
      + ends(l, area("M9 26L11.2 15.6H20V26Z", METAL) + area("M10.2 25.2L12 16.4H19.2V25.2Z", GLASS) + pane(22.6, 16, 7, 10)) + door(33, 16, 29) + door(179, 16, 29) + each([48, 67, 86], x => louvre(x, 16, 16, 12)) + each([108, 121], x => pane(x, 16, 9, 8)) + louvre(136, 16, 16, 12) + louvre(155, 16, 16, 12) + seam(104.6, 13, 32) + seam(133, 13, 32) + box(98, 8, 20, 3, ROOF)
      + ends(l, lamp(8.4, 38.6) + steps(34)) + plough(l) + buffers(l)],
    modern:[218, ["#3f6f9e", "#d5d7d6"], (l, a, b) => arm(54, 11, false) + arm(166, 11, true) + box(74, 8.6, 30, 2.4, ROOF) + wire(108, 150, 11) + bogie(36, 70) + bogie(148, 182) + chest(84, 50, 9) + body("M7 48V36L18 12.6L21 11H197L200 12.6L211 36V48Z", a, area("M0 48V40H86L104 11H140L122 40H218V48Z", b) + box(0, 10, l, 2.4, ROOF) + shade(l, 12.4, 48))
      + ends(l, area("M12.6 27L18.4 14.8H26V24L23 27Z", GLASS) + area("M9 34L11.6 28.6H16L14 34Z", GLASS) + lamp(10, 31.4)) + door(31, 15, 31) + door(179, 15, 31) + mesh(50, 13.6, 20, 4) + mesh(150, 13.6, 20, 4) + seam(47, 13, 33) + seam(76, 13, 33) + seam(144, 13, 33) + seam(173, 13, 33) + ends(l, area("M7 48H20L17 56H11Z", DARK)) + buffers(l)],
    fast:[224, ["#8d2a33", "#45494b"], (l, a, b) => arm(66, 10.6, false) + arm(160, 10.6, true) + bogie(38, 74) + bogie(150, 186) + chest(88, 48, 9) + body("M7 48Q6 38 11 33Q22 16 40 11.6Q44 10.4 50 10.4H174Q180 10.4 184 11.6Q202 16 213 33Q218 38 217 48Z", a, area("M0 48V41H224V48Z", b) + area("M44 9H180V13.4H44Z", ROOF) + shade(l, 13.4, 48))
      + ends(l, area("M20 26Q28 17 37 14.6V26Z", GLASS) + box(26.6, 18, .8, 8, METAL) + area("M11 35L14 31.4H21L18 35Z", GLASS) + lamp(13, 32)) + door(41, 15.4, 30.6) + door(175, 15.4, 30.6) + mesh(60, 15.4, 104, 4.6) + each([84, 112, 140], x => box(x - .6, 15, 1.2, 5.4, a)) + seam(58, 14, 32) + seam(166, 14, 32) + ends(l, area("M8 48H22L18 56H12Z", DARK)) + buffers(l)],
    // --- railcars and units
    railbus:[168, ["#a5342b", "#ddd3b6"], (l, a, b) => axle(36, 5.4) + axle(132, 5.4) + chest(56, 24, 7) + reservoir(84, 14) + chest(102, 12, 6) + body("M7 46V22L9.6 13L12 11H156L158.4 13L161 22V46Z", a, box(0, 31.4, l, 4.4, b) + box(0, 10, l, 3, ROOF) + shade(l, 13, 46)) + ends(l, area("M9 27L9 22L11 16H15.4V27Z", GLASS)) + door(20, 15.6, 30, 10) + door(128, 15.6, 30, 10)
      + each(row(34, 5, 17.6), x => window2(x, 16, 14.4, 11.4)) + pane(142, 16, 9, 11.4) + box(52, 8.4, 18, 2.6, ROOF) + box(98, 8.4, 10, 2.6, DARK) + ends(l, lamp(8, 38)) + buffers(l)],
    tower:[158, ["#8c2f33", "#ddd3b6"], (l, a, b) => axle(38, 5.6) + axle(120, 5.6) + chest(56, 20) + reservoir(80, 16) + area("M56 13L59 3.4H81L84 13Z", a) + box(57, 2.2, 26, 1.8, ROOF) + pane(61, 5.2, 8, 5.6) + pane(71, 5.2, 8, 5.6) + body("M7 46V16Q8 12.4 12 12H146Q150 12.4 151 16V46Z", a, box(0, 13, l, 16.6, b) + box(0, 11, l, 3, ROOF) + shade(l, 14, 46))
      + ends(l, pane(9, 17, 6, 10.4)) + door(17, 17, 28.6) + door(133, 17, 28.6) + each(row(29, 7, 14.4), x => window2(x, 17, 11, 10.6)) + each([40, 104], x => box(x, 9.6, 6, 2.2, METAL)) + louvre(60, 34, 14, 7) + ends(l, lamp(8, 37) + steps(18)) + buffers(l)],
    railcar:[250, ["#a5342b", "#ddd3b6"], (l, a, b) => bogie(36, 64) + bogie(186, 214) + chest(80, 40) + reservoir(124, 16) + chest(146, 22, 6) + body("M7 46V28Q8 13 20 11.6L24 11H226L230 11.6Q242 13 243 28V46Z", a, box(0, 12, l, 16.6, b) + box(0, 10, l, 3, ROOF) + shade(l, 13, 46)) + ends(l, area("M9.4 27Q10.6 17.6 15 16.4H18V27Z", GLASS)) + door(22, 16, 29.6, 9) + door(112, 16, 29.6, 11) + door(219, 16, 29.6, 9)
      + each(row(35, 5, 15), x => window2(x, 16.4, 12, 10.8)) + each(row(128, 6, 15), x => window2(x, 16.4, 12, 10.8)) + each([54, 88, 150, 196], x => box(x, 8.6, 7, 2, METAL)) + louvre(66, 34, 18, 7) + ends(l, lamp(8.6, 36) + steps(23, 7)) + buffers(l)],
    unit:[286, ["#4d8a3d", "#d5d7d6"], (l, a, b) => bogie(36, 62) + bogie(131, 155) + bogie(224, 250) + body("M7 50V36Q8 30 12 26L20 15Q23 12 29 12H140V50Z", b, area("M0 50V11H44L32 50Z", a) + box(0, 42, l, 8, a) + shade(l, 14, 50)) + flip(l, body("M7 50V36Q8 30 12 26L20 15Q23 12 29 12H140V50Z", b, area("M0 50V11H44L32 50Z", a) + box(0, 42, l, 8, a) + shade(l, 14, 50)))
      + box(140, 14, 6, 34, DARK) + each([141.4, 143, 144.6], x => box(x - .3, 14, .6, 34, METAL, .5)) + ends(l, area("M13 29L22 16.4H33V29Z", GLASS) + lamp(9, 35) + area("M8 50H24L20 56H12Z", DARK)) + box(40, 17.6, 98, 11.4, GLASS) + box(148, 17.6, 98, 11.4, GLASS) + each([60, 116, 162, 200, 230], x => box(x, 17.6, .9, 11.4, METAL, .55))
      + each([78, 180], x => box(x - .6, 16, 22.4, 32.6, METAL) + box(x + .4, 17, 9.8, 30.6, a) + box(x + 11, 17, 9.8, 30.6, a) + box(x + 2.4, 19, 6, 20, GLASS) + box(x + 13, 19, 6, 20, GLASS)) + box(46, 9, 44, 3, ROOF) + box(104, 8, 24, 4, ROOF) + box(158, 8, 30, 4, ROOF) + box(204, 9, 34, 3, ROOF)],
    double:[290, ["#d5d7d6", "#2f6086"], (l, a, b) => arm(56, 9, false) + bogie(32, 60) + bogie(108, 132) + bogie(158, 182) + bogie(230, 258) + body("M7 50V31L16 13L20 7.6H142V50Z", a, box(0, 26.4, l, 5, b) + box(0, 45, l, 5, b) + box(0, 7, l, 2, ROOF) + shade(l, 9, 50)) + body("M148 50V7.6H270L274 13L283 31V50Z", a, box(0, 26.4, l, 5, b) + box(0, 45, l, 5, b) + box(0, 7, l, 2, ROOF) + shade(l, 9, 50))
      + box(142, 11, 6, 36, DARK) + ends(l, area("M12 29.6L18 16.4H25V29.6Z", GLASS) + lamp(8.6, 33) + area("M8 50H22L19 56H12Z", DARK) + door(30, 18, 30)) + louvre(44, 12, 32, 12) + each(row(82, 4, 14), x => pane(x, 12.6, 12, 8)) + each(row(82, 3, 9.6), x => pane(x - 6, 33.4, 8, 8)) + each(row(152, 6, 14), x => pane(x, 12.6, 12, 8)) + each(row(187, 4, 11), x => pane(x, 34.4, 9.6, 7.6))
      + each([112, 160], x => box(x - .6, 24.6, 17.2, 24, METAL) + box(x + .3, 25.6, 7.3, 22.2, b) + box(x + 8.4, 25.6, 7.3, 22.2, b) + box(x + 2, 28, 4, 11, GLASS) + box(x + 10, 28, 4, 11, GLASS))],
    highspeed:[300, ["#d5d7d6", "#a5342b"], (l, a, b) => arm(128, 12.4, true) + bogie(54, 84) + bogie(136, 164) + bogie(216, 246) + body("M5 50Q4 44 12 40Q34 27 56 16Q64 12.4 76 12.4H147V50Z", a, box(0, 37, l, 3, b) + box(60, 11, 240, 3, ROOF) + shade(l, 14, 50)) + flip(l, body("M5 50Q4 44 12 40Q34 27 56 16Q64 12.4 76 12.4H147V50Z", a, box(0, 37, l, 3, b) + box(60, 11, 240, 3, ROOF) + shade(l, 14, 50)))
      + box(147, 14, 6, 34, DARK) + ends(l, area("M42 27.6Q50 21.6 60 17.4L64 17V27.6Z", GLASS) + area("M15 37.6L22 34H30L25 37.6Z", GLASS) + box(19, 35.2, 5, 1.6, LAMP) + area("M6 50H34L28 56H14Z", DARK)) + door(69, 18, 29) + door(223, 18, 29) + box(82, 18.6, 62, 9, GLASS) + box(156, 18.6, 62, 9, GLASS) + each([97, 112, 127, 171, 186, 201], x => box(x, 18.6, 1, 9, METAL, .5)) + seam(80, 14, 34) + seam(220, 14, 34)],
    trolley:[104, ["#d0a02c", "#3a3d3f"], (l, a, b) => axle(28, 5.4) + axle(76, 5.4) + box(8, 42, 88, 4.4, b) + body("M12 42V22L16 13H46V42Z", a, shade(l, 13, 42)) + box(13, 11, 35, 2.2, ROOF) + area("M15 27V23L18 16H25V27Z", GLASS) + pane(28, 16, 7, 11) + door(37, 16, 26) + box(48, 33, 46, 9, a) + box(48, 33, 46, .9, WHITE, .3) + each(row(58, 4, 9), x => seam(x, 34, 8)) + line("M54 33V16L82 10L90 17V24", a, 2.4) + line("M54 22L68 13.4", METAL, 1.2) + box(51, 30, 7, 4, DARK) + line("M90 24V27H87.6", METAL, 1)
      + chest(42, 18, 6) + lamp(12.6, 34) + box(22, 8.6, 5, 2.6, "#d9822b") + buffers(l)],
    // --- wagons
    oldcoach:[166, ["#2f5a46", "#ddd3b6"], (l, a, b) => axle(36, 5.6) + axle(130, 5.6) + chest(64, 18, 6) + reservoir(90, 14) + body("M7 46V17L9 14H157L159 17V46Z", a, box(0, 31.6, l, 1, b) + shade(l, 14, 46)) + area("M5 15Q12 9.4 26 9H140Q154 9.4 161 15Z", ROOF) + each([50, 82, 114], x => box(x, 6.4, 4, 3, DARK))
      + each(row(27, 7, 16.4), x => window2(x, 18, 11, 11)) + each(row(24, 8, 16.4), x => seam(x, 15, 31)) + ends(l, door(11, 17, 29, 9) + steps(12, 8)) + line("M7 40H159", BLACK, .6, .3) + buffers(l)],
    coach:[276, ["#4d6a3a", "#ddd3b6"], (l, a, b) => bogie(32, 60) + bogie(216, 244) + chest(92, 30) + reservoir(128, 18) + chest(154, 20, 6) + body("M7 47V15Q8 12 12 12H264Q268 12 269 15V47Z", a, box(0, 15, l, 14, b) + shade(l, 12, 47)) + area("M7 13Q14 8 26 8H250Q262 8 269 13Z", ROOF) + each(row(44, 7, 30), x => box(x, 6.4, 7, 2, DARK))
      + ends(l, door(11, 16, 31, 9)) + pane(25, 17, 7, 8) + each(row(37, 10, 20.4), x => window2(x, 16, 15, 12)) + pane(243, 17, 7, 8) + line("M7 41H269", BLACK, .6, .3) + ends(l, steps(12, 8)) + buffers(l)],
    newcoach:[288, ["#d5d7d6", "#2f6086"], (l, a, b) => bogie(34, 64) + bogie(224, 254) + chest(86, 116, 8) + body("M6 49V14Q7 10.6 12 10.6H276Q281 10.6 282 14V49Z", a, box(0, 14.6, l, 15.4, b) + box(0, 43, l, 1.6, b) + box(0, 10, l, 3, ROOF) + shade(l, 13, 49)) + box(40, 17, 210, 10.6, GLASS) + each(row(61, 9, 21), x => box(x, 17, 1, 10.6, METAL, .55))
      + each([20, 256], x => box(x - .8, 15, 13.6, 33.4, METAL) + box(x, 15.8, 12, 32.6, a) + box(x + 3, 18, 6, 15, GLASS)) + each([70, 190], x => box(x, 8.2, 34, 2.6, ROOF) + louvre(x + 4, 8.8, 26, 1.8)) + box(236, 32, 9, 3, LAMP, .8) + buffers(l)],
    twolevel:[288, ["#d5d7d6", "#a5342b"], (l, a, b) => bogie(32, 60) + bogie(228, 256) + body("M6 50V13L12 6H276L282 13V50Z", a, box(0, 25.4, l, 5, b) + box(0, 5, l, 2.4, ROOF) + shade(l, 7.4, 50)) + body("M78 50H210V54H82Z", a, shade(l, 48, 54)) + each(row(56, 11, 16), x => pane(x, 11.4, 13.6, 9)) + each(row(80, 8, 16), x => pane(x, 35, 13.6, 9))
      + each([18, 254], x => box(x - .8, 21, 17.6, 28, METAL) + box(x, 22, 7.6, 27, b) + box(x + 8.4, 22, 7.6, 27, b) + box(x + 1.8, 25, 4, 11, GLASS) + box(x + 10.2, 25, 4, 11, GLASS)) + louvre(17, 11, 26, 6) + buffers(l)],
    baggage:[220, ["#5a4238", "#ddd3b6"], (l, a, b) => bogie(32, 60) + bogie(160, 188) + chest(84, 26) + reservoir(114, 18) + body("M7 47V15Q8 12 12 12H208Q212 12 213 15V47Z", a, box(0, 34, l, 2.4, b) + shade(l, 12, 47)) + area("M7 13Q14 8 26 8H194Q206 8 213 13Z", ROOF) + each([48, 104, 160], x => box(x, 6.4, 7, 2, DARK))
      + each([46, 142], x => box(x - .8, 14.6, 31.6, 31, METAL) + box(x, 15.4, 30, 30.2, a) + box(x, 15.4, 30, 30.2, BLACK, .12) + seam(x + 15, 16, 30) + pane(x + 3, 18, 9, 7) + pane(x + 18, 18, 9, 7) + box(x + 12, 31, 1.4, 4, METAL)) + door(15, 16, 31) + each([88, 101, 114], x => pane(x, 18, 9, 7)) + pane(190, 18, 9, 7) + ends(l, steps(15, 8)) + buffers(l)],
    guards:[122, ["#5a4238", "#a9adad"], (l, a, b) => axle(32, 5.6) + axle(90, 5.6) + chest(50, 18, 6) + box(6, 42.6, 110, 3.6, DARK) + body("M26 43V15H114V43Z", a, shade(l, 15, 43)) + each(row(33, 11, 7.4), x => seam(x, 16, 27)) + area("M5 15Q12 9.4 24 9H102Q112 9.4 119 15Z", ROOF) + box(74, 3, 3.4, 7, DARK) + box(72.6, 2.2, 6.2, 1.6, DARK)
      + line("M9 43V15M16 43V31M9 31H26M9 36H26", b, 1) + pane(46, 20, 11, 9) + pane(84, 20, 11, 9) + door(98, 17, 26, 9) + steps(10, 8) + box(114, 34, 3, 3, "#c8442f") + buffers(l)],
    boxcar:[148, ["#6b3f35", "#a9adad"], (l, a, b) => axle(34, 5.6) + axle(114, 5.6) + line("M44 47L62 53H86L104 47", FRAME, 1.6) + box(6, 43, 136, 3.6, DARK) + body("M8 44V15H140V44Z", a, shade(l, 15, 44)) + each(row(13.4, 23, 5.4), x => box(x, 16, .6, 28, BLACK, .25)) + area("M5 15.6Q12 9.6 26 9.2H122Q136 9.6 143 15.6Z", ROOF)
      + each([26, 116], x => louvre(x - 6, 18, 14, 6)) + box(56, 15.6, 34, 28.4, a) + box(56, 15.6, 34, 28.4, BLACK, .14) + line("M56 44V15.6H90V44M56 20H90M56 38H90M73 16V44", b, .9) + line("M54 15.4H124", b, 1.2) + ends(l, line("M9 44V16", b, 1.2)) + box(14, 35, 12, 6, BLACK, .4) + buffers(l)],
    opencar:[160, ["#6b3f35", "#2b2d2e"], (l, a, b) => bogie(28, 50) + bogie(110, 132) + box(6, 43, 148, 3.6, DARK) + area("M12 24L22 17L34 19L48 14.6L62 18L78 13.6L94 17.6L108 14.8L124 19L138 17L148 24Z", b) + line("M22 17L30 22M48 14.6L56 21M78 13.6L88 21M108 14.8L116 21", WHITE, .7, .14) + body("M8 44V22H152V44Z", a, shade(l, 22, 44)) + box(7, 21.4, 146, 1.8, a)
      + each(row(8, 10, 15.8), x => box(x, 22, 2.2, 22, BLACK, .28) + box(x, 22, .6, 22, WHITE, .2)) + box(68, 23, 24, 21, BLACK, .14) + line("M80 23V44", METAL, .7) + box(26, 32, 12, 6, BLACK, .4) + buffers(l)],
    tankcar:[166, ["#a9adad", "#c9772a"], (l, a, b) => bogie(28, 50) + bogie(116, 138) + box(6, 43, 154, 3.6, DARK) + each([38, 128], x => area(`M${x - 9} 44L${x - 6} 36H${x + 6}L${x + 9} 44Z`, FRAME)) + `<rect x="14" y="14" width="138" height="26" rx="9" fill="${a}"/>` + `<rect x="17" y="15.6" width="132" height="2.4" rx="1.2" fill="${WHITE}" opacity=".35"/>` + box(17, 33, 132, 5, BLACK, .16)
      + box(18, 25, 130, 2.6, b) + each([46, 83, 120], x => seam(x, 14, 26)) + box(76, 10, 14, 4.4, METAL) + box(78, 8.4, 10, 2, DARK) + rail("M52 11.6H76M90 11.6H114M52 14V9M114 14V9M52 9H70M96 9H114") + line("M96 14V44M102 14V44M96 20H102M96 26H102M96 32H102M96 38H102", METAL, .8) + box(28, 28.6, 13, 5, WHITE, .75) + buffers(l)],
  };
  return Object.fromEntries(Object.entries(kinds).map(([k, v]) => [k, [names[k], ...v]]));
})();
function drawingText(kind, colors) {
  const [, length, usual, draw] = DRAWINGS[kind], [a, b] = colors || usual;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${length} 60" width="${length * 2}" height="120">${draw(length, a, b)}</svg>`;
}
const drawingFile = (kind, colors) => new Blob([drawingText(kind, colors)], {type:"image/svg+xml"});
/// Those offered for wagons, the others are for locomotives
const WAGONS = new Set(["oldcoach", "coach", "newcoach", "twolevel", "baggage", "guards", "boxcar", "opencar", "tankcar"]);
