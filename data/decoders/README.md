# Definitions of decoders

`definitions.bin` says what the CVs of about 3 900 decoder models mean. It is a
conversion of the decoder definitions and of the "Comprehensive" programmer of
[JMRI](https://www.jmri.org/), made by `tools/export_decoders.py`.

The definitions are copyright of their authors and of the JMRI project. They are free
software under the GNU General Public License version 2, see `COPYING`, and so is this
converted copy. The XML files they come from are at <https://github.com/JMRI/JMRI> in
`xml/decoders` and `xml/programmers`; the exact version is written in the first part of
the file (`"source"`).

Changes against the originals: texts only in English and Czech, a few common ones translated
into Czech, numbers of CVs with index registers written in one way, modules
programmed over LocoNet and CVs with the special access of TCS WOW decoders left out.

Hradlo does not contain this data. It reads the file when it runs, and without it only
the settings common to all decoders are offered.

To update it:

```sh
git clone --depth 1 https://github.com/JMRI/JMRI.git
python3 -I tools/export_decoders.py path/to/JMRI
```
