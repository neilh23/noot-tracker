# For coding agents

This file is for a coding agent (an LLM that writes code) that works in this repository.

## The rules of the project

The rules for all work here are in [CLAUDE.md](CLAUDE.md): how to write code and text, how to test, and when a module gets a new version. Read it first and keep to it.

## To write or change a module

A module is a synth, a drum, an instrument, an effect, a modulator, a note effect or a visualizer of noot.

Read [docs/WRITING_A_MODULE.md](docs/WRITING_A_MODULE.md) from start to end, and follow its steps. It has the rules that every module keeps, the module interface, the sound library, two whole example modules with their tests, and a checklist. You do not need to read the source code of the program to write a module.

For an agent that loads skills, the short form of the guide is the skill [.claude/skills/write-noot-module/SKILL.md](.claude/skills/write-noot-module/SKILL.md).

## Where things are

| For | Read |
|---|---|
| What the program is and how to build it | [README.md](README.md) |
| The words that noot uses for its parts | [GLOSSARY.md](GLOSSARY.md) |
| What the program must do | [REQUIREMENTS.md](REQUIREMENTS.md) |
| How it is built | [design/README.md](design/README.md) |
| Every module with its settings | [docs/REFERENCE.md](docs/REFERENCE.md) |
