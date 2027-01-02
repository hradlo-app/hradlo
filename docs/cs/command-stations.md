# Centrály

Druh a adresu centrály vyberte na úvodní obrazovce. Sloupec `--system` je pro [příkazový
řádek](https://hradlo-app.github.io/hradlo/development.html#running-from-the-source).

| `--system` | Centrála | Adresa | Číslo snímače v plánu |
|---|---|---|---|
| `loconet` | LocoNet po síti, LbServer | počítač, port 5550 | snímač LocoNetu |
| `loconet-tcp` | LocoNet po síti, binárně | počítač, port 5550 | snímač LocoNetu |
| `loconet-usb` | LocoBuffer, PR3, PR4, DCS 52/210+/240 | sériový port | snímač LocoNetu |
| `z21` | Roco a Fleischmann Z21, další se stejným protokolem (DR5000, YaMoRC) | počítač, port 21105 | vstup R-Bus (modul 1 = 1–8, modul 2 = 9–16) nebo snímač LocoNetu |
| `xpressnet` | Lenz 23151 po síti | počítač, port 5550 | adresa modulu × 8 + vstup |
| `xpressnet-usb` | Lenz LI-USB, 23151, LI101F | sériový port | adresa modulu × 8 + vstup |
| `dcc-ex` | DCC-EX a DCC++ po síti | počítač, port 2560 | snímač nastavený v DCC-EX |
| `dcc-ex-usb` | DCC-EX a DCC++ přes USB | sériový port | snímač nastavený v DCC-EX |
| `nce` | NCE Power Pro, Power Cab, rozhraní USB | sériový port | (číslo AIU − 1) × 16 + vstup |
| `ecos` | ESU ECoS, Märklin Central Station 1 | počítač, port 15471 | (modul S88 − 1) × 16 + vstup |
| `marklin` | Märklin Central Station 2 a 3 | počítač, port 15731 | kontakt S88 v centrále |

**Na skutečném kolejišti jsme vyzkoušeli jen `loconet`.** Zkouška zahrnovala výhybky, návěstidla,
vlaky, automatický provoz a jednu lokomotivu na programovací koleji. Ostatní systémy jsme zkoušeli
jen s napodobeninami. Od uživatele víme, že `xpressnet` funguje s centrálou Lenz na malém zkušebním
kolejišti se třemi úseky.

Po připojení:

1. Porovnejte úseky na panelu s kolejištěm.
2. Vyzkoušejte jednu výhybku a jednu lokomotivu.
3. Teprve potom spusťte vlaky.

Když se všechny výhybky přestavují na špatnou stranu, otevřete úpravu plánu. Zaškrtněte „Prohodit
přímo a odbočku u všech výhybek a návěstidel“. Výrobci nepoužívají pro přímý směr stejný výstup.
LocoNet toto nastavení nepotřebuje. Pro jednu výhybku viz [Plán kolejiště](guide/layout-plan.md).

Funkce F9 až F28 můžete používat se všemi systémy. Zkoušeli jsme je jen v simulátoru. Centrály
XpressNet potřebují pro F13 až F28 verzi 3.6. Některé starší centrály NCE tyto funkce také nemají.

Centrály NCE a Märklin nehlásí stav napájení kolejí. Zapněte napájení jednou tlačítkem v záhlaví. Do
té doby Hradlo jeho stav nezná. NCE nemá povel k zastavení všech vlaků. Stop tam proto vypne
napájení kolejí.

S centrálou Märklin Central Station 2 nebo 3 řídí Hradlo lokomotivy DCC, Motorola i mfx. Umí z ní
také načíst seznam lokomotiv, viz [Lokomotivy](guide/locomotives.md). Lokomotivy Selectrix Hradlo
nepodporuje. Všechno jsme zkoušeli jen s napodobeninou.

Když mají výhybky a návěstidla dekodéry Motorola, otevřete úpravu plánu. Zaškrtněte „Výhybky a
návěstidla mají dekodéry Motorola“. Bez zaškrtnutí Hradlo posílá povely DCC.

Do DCC-EX Hradlo posílá každou minutu modelového času tento čas. DCC-EX ho pak předává připojeným
ovladačům a dekodérům na koleji. Původní DCC++ tuto funkci ani vlastní točny nemá. Točny popisuje
[Plán kolejiště](guide/layout-plan.md). Modelový čas i točny jsme zkoušeli jen s napodobeninou
DCC-EX.

Jiné systémy, například SPROG, CBUS (MERG), C/MRI, OpenLCB, EasyDCC, TAMS a Zimo, Hradlo
nepodporuje. Nepodporuje ani více připojení najednou.
