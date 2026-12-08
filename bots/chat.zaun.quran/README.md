# Quran

Read the Quran in Arabic with an English translation, search it, post an aya a day, and hear
it recited in a voice channel.

| Command | Does |
|---|---|
| `/ayah reference: 2:255` | the aya in Arabic and English. `1:1-7` shows up to 10 ayat; `al-baqarah 255` and `البقرة 255` work too. `show:` picks Arabic only or English only |
| `/surah surah: al-kahf` | the sura's Arabic and English names, where it was revealed, its place in the order of revelation, and how many ayat it has |
| `/search words: lord of the worlds` | ayat matching the words, in English or Arabic (quran.com's search) |
| `/random` | a random aya |
| `/recite what: al-mulk` | recites a whole sura, or ayat (`2:255`, `67:1-10`), in the voice channel you are in. `reciter:` picks one of twelve reciters (Mishary Alafasy by default) |
| `/recite-stop` | stops, and the bot leaves the voice channel |
| `/quran-daily channel channel: #quran hour: 6` | posts an aya every day at that hour (UTC). `off` and `show` too. For members who can manage the community |
| `/quran` | where everything comes from |

The Arabic is quran.com's Uthmani text, shown exactly as quran.com gives it. Each aya ends with
its number, ﴿٢٥٥﴾, and a sura's first aya comes after the basmala (except in Al-Fatihah,
where it is the first aya, and At-Tawbah). Every aya links to quran.com.

The English is **Marmaduke Pickthall**'s *The Meaning of the Glorious Koran* (1930), which is
in the public domain.

The daily aya goes through every aya of the Quran once in 6236 days, in a fixed, scattered
order. If quran.com can't be reached at the hour, the bot tries again every hour that day.

## Recitation

`/recite` joins the voice channel you are in. Voice channels play Opus audio and quran.com's
recordings are MP3, so the bot converts each aya as it is recited. Nothing is stored. The bot
leaves when it finishes, when you use `/recite-stop`, or when everyone else has left.
A new `/recite` replaces the one playing.

Reciters: Mishary Rashid Alafasy, AbdulBaset AbdulSamad (Murattal and Mujawwad), Mahmoud
Khalil Al-Husary (and Muallim), Mohamed Siddiq al-Minshawi (Murattal and Mujawwad),
Abdur-Rahman as-Sudais, Sa'ud ash-Shuraym, Abu Bakr al-Shatri, Hani ar-Rifai and Mohamed
al-Tablawi.

## What it needs

- **View channel**, **send messages**, **embed links**: to answer, and to post the daily aya.
- **Voice**, **connect** and **speak**: for `/recite`.
- **Internet access to quran.com only**: `api.quran.com` (text, translation, search,
  recitation lists) and its audio hosts `verses.quran.com` and `mirrors.quranicaudio.com`.
  The requests leave from the community's host, so quran.com learns the host's address and
  what is looked up. Nothing about members is sent.
- **Timers** and **storage** (64 KiB): the daily aya's channel and hour.

## Source

[sources/quran](https://github.com/zaunchat/official-bots/tree/main/sources/quran), MIT OR
Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).

The package includes two other libraries: nanomp3 (MIT OR Apache-2.0), which decodes the
recordings, and opus-pure (BSD-3-Clause), which encodes them for voice. opus-pure's notice:

> Copyright 2026 Stephen Berry. Copyright 2026 restsend.com. Copyright 2001-2023 Xiph.Org,
> Skype Limited, Octasic, Jean-Marc Valin, Timothy B. Terriberry, CSIRO, Gregory Maxwell, Mark
> Borgerding, Erik de Castro Lopo, Mozilla, Amazon.
>
> Redistribution and use in source and binary forms, with or without modification, are
> permitted provided that the following conditions are met: Redistributions of source code
> must retain the above copyright notice, this list of conditions and the following
> disclaimer. Redistributions in binary form must reproduce the above copyright notice, this
> list of conditions and the following disclaimer in the documentation and/or other materials
> provided with the distribution. Neither the name of Internet Society, IETF or IETF Trust,
> nor the names of specific contributors, may be used to endorse or promote products derived
> from this software without specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS
> OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
> MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
> COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
> EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
> SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
> HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR
> TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE,
> EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
>
> Opus is subject to the royalty-free patent licenses specified by the Xiph.Org Foundation
> (https://datatracker.ietf.org/ipr/1524/), Microsoft Corporation
> (https://datatracker.ietf.org/ipr/1914/) and Broadcom Corporation
> (https://datatracker.ietf.org/ipr/1526/).
