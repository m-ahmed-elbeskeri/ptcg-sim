#!/bin/bash
# time budget: s256 only for Slowking + Honchkrow; stop the s256 run after its Honchkrow line
cd /c/Users/A/Downloads/PokemonTCG
until grep -q "^s256 02_Rocket" evals/2026-11-11/q3.log; do sleep 5; done
pid=$(powershell -c "(Get-CimInstance Win32_Process -Filter \"Name like 'python%'\" | ? { \$_.CommandLine -like '*sidepilot.py*--tag s256*' }).ProcessId")
echo "stopping s256 pid $pid"
powershell -c "Stop-Process -Id $pid"
