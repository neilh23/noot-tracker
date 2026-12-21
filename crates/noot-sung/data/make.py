# Makes dictionary.txt from the CMU Pronouncing Dictionary, as it comes with pocketsphinx:
#   python3 make.py /usr/share/pocketsphinx/model/en-us/cmudict-en-us.dict > dictionary.txt
# One word to a line, in the order of their bytes: the word, a space, and one character for
# each sound, which is '0' plus the place of the sound in SOUNDS (src/lib.rs). Only the first
# way of saying a word is kept.
import sys

SOUNDS = "IY IH EH AE AA AO UH UW AH ER EY AY OY AW OW P B T D K G F V TH DH S Z SH ZH HH CH JH M N NG L R W Y".split()
words = {}
for line in open(sys.argv[1], encoding="ascii"):
    word, *sounds = line.split()
    if "(" not in word and word not in words:
        words[word] = "".join(chr(ord("0") + SOUNDS.index(sound)) for sound in sounds)
out = sys.stdout.buffer
for word in sorted(words, key=lambda word: word.encode()):
    out.write(f"{word} {words[word]}\n".encode())
