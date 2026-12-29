# Instalace a aktualizace

Stáhněte balíček pro svůj systém z [posledního
vydání](https://github.com/hradlo-app/hradlo/releases/latest).

| Systém | Balíček | První spuštění |
|---|---|---|
| Windows 10 a 11 (64bitové) | `Hradlo-Setup.exe` | Spusťte instalátor. Správce počítače nepotřebuje. Když se objeví „Systém Windows ochránil váš počítač“, klikněte na „Další informace“ a potom na „Přesto spustit“. |
| macOS 11 a novější | `Hradlo.dmg` | Otevřete soubor. Přetáhněte Hradlo do Aplikací. První spuštění macOS zablokuje. Otevřete Nastavení systému, Soukromí a zabezpečení. Klikněte na „Přesto otevřít“. |
| Ubuntu 22.04, Debian 12 a novější (x86-64) | `hradlo-linux-amd64.deb` | Spusťte `sudo apt install ./hradlo-linux-amd64.deb`. Potom spusťte Hradlo z nabídky. |
| Ubuntu 22.04, Debian 12 a novější (ARM, 64bitový, i Raspberry Pi) | `hradlo-linux-arm64.deb` | Spusťte `sudo apt install ./hradlo-linux-arm64.deb`. Potom spusťte Hradlo z nabídky. |
| Jiný Linux (x86-64) | `hradlo-linux-x86_64.tar.gz` | Nainstalujte GTK 3 a WebKitGTK 4.1. Rozbalte soubor. Spusťte `./hradlo/hradlo`. |
| Jiný Linux (ARM, 64bitový) | `hradlo-linux-aarch64.tar.gz` | Nainstalujte GTK 3 a WebKitGTK 4.1. Rozbalte soubor. Spusťte `./hradlo/hradlo`. |

Systémy varují, protože balíčky nemají placený certifikát. Složku `decoders` nechte vedle programu.
Obsahuje katalog dekodérů.

Ve Windows potřebuje Hradlo pro své okno WebView2 od Microsoftu. Když chybí, instalátor ho doplní
z internetu. Když se okno hned po spuštění zavře nebo zůstane prázdné, nainstalujte
[WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) sami.

## Aktualizace

Po spuštění se Hradlo zeptá GitHubu na poslední vydání. Když existuje novější verze, úvodní
obrazovka ukáže, co je nového, a tlačítko „Nainstalovat a restartovat“. Ukáže i změny verzí, které
jste přeskočili. Po kliknutí na tlačítko udělá Hradlo tyto kroky:

1. Stáhne balíček.
2. Porovná balíček s kontrolním součtem z GitHubu.
3. Vymění aplikaci a znovu ji spustí.

Vaše profily se nezmění. Bez vašeho kliknutí Hradlo nic nenainstaluje. Nic nenainstaluje ani s
otevřeným panelem, takže se při aktualizaci nemůže pohybovat žádný vlak. Bez připojení k internetu
se nestane nic.

![Úvodní obrazovka nabízí novou verzi](../../images/cs/update.webp)

V těchto případech se Hradlo nemůže vyměnit samo:

- Nainstalovali jste ho z balíčku `.deb`.
- Sestavili jste ho ze zdrojového kódu.
- Je ve složce, do které nesmíte zapisovat, například `C:\Program Files`.
- GitHub sdělil jen číslo nové verze.

Úvodní obrazovka pak jen otevře stránku s vydáním. Ve Windows není k instalaci ani k aktualizaci
potřeba správce počítače.

Dotaz na GitHub neobsahuje žádné údaje o vás ani o vašem kolejišti. Když ho chcete vypnout, klikněte
na úvodní obrazovce na „Nastavení…“. Potom zrušte zaškrtnutí „Hledat po spuštění novou verzi“.
