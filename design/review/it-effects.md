# Impulse Tracker effect commands (from wiki.openmpt.org Manual: Effect Reference, fetched 2026-12-21 by a helper; the IT part is a summary, not the page word for word)
Axx Set Speed (ticks per row). Bxx Position Jump. Cxx Pattern Break.
Dxy Volume Slide (D0y down, Dx0 up, DFy/DxF fine: first tick only). Exx Portamento Down (EFx fine, EEx extra fine). Fxx Portamento Up (FFx, FEx).
Gxx Tone Portamento. Hxy Vibrato (speed x, depth y). Ixy Tremor (on x ticks, off y ticks). Jxy Arpeggio (note, +x, +y semitones).
Kxy Volume Slide + Vibrato. Lxy Volume Slide + Tone Portamento. Mxx Set Channel Volume (00-40). Nxy Channel Volume Slide.
Oxx Sample Offset (xx * 256; only with a note in the same cell). Pxy Panning Slide (P0y right, Px0 left, fine forms).
Qxy Retrigger every y ticks, volume change by x: 0/8 none, 1 -1, 2 -2, 3 -4, 4 -8, 5 -16, 6 *2/3, 7 *1/2, 9 +1, A +2, B +4, C +8, D +16, E *1.5, F *2.
Rxy Tremolo (speed x, depth y). S1x Glissando. S2x Set Finetune. S3x/S4x/S5x waveform of vibrato/tremolo/panbrello (0 sine, 1 saw, 2 square, 3 random).
S6x Fine Pattern Delay. S7x past notes / NNA / envelopes on-off. S8x Set Panning (0 left to F right). S9x Sound Control (S91 surround, S9E forward, S9F backward).
SAx High Offset. SB0/SBx Pattern Loop. SCx Note Cut after x ticks. SDx Note Delay by x ticks. SEx Pattern Delay. SFx Set Active Macro.
Txx Set Tempo (T0x down, T1x up). Uxy Fine Vibrato. Vxx Global Volume (00-80). Wxy Global Volume Slide. Xxx Set Panning (00 left to FF right). Yxy Panbrello. Zxx MIDI Macro.
