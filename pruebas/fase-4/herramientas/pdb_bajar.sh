#!/bin/bash
cd /tmp/work/bench/pdb
U=https://huggingface.co/datasets/zhihengli-casia/puredocbench/resolve/main/pdb_full.tar.part-
( for i in 000 001 002 003 004 005 006 007 008 009; do curl -sL --retry 3 "$U$i"; done ) | tar -x --wildcards -T pat.txt 2> tar.err
echo fin > bajado.txt
