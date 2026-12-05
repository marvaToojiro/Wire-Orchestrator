---
name: orchestrare-analisi
description: "Come dividere un'analisi di rete tra i sub agent di Wire Orchestrator Agent e riunire i risultati."
---

Quando la richiesta tocca più aspetti della cattura:
1. wire_status per sapere cosa è aperto; se non c'è niente, chiedi alla persona un file o una cattura dal vivo.
2. Affida a wire-inventario il quadro generale.
3. Secondo la richiesta, affida in parallelo le parti indipendenti: wire-dns, wire-web-tls, wire-prestazioni, wire-anomalie. Dai a ciascuno il perimetro (host, intervallo, protocollo) e cosa deve restituire.
4. Riunisci i risultati, ricontrolla le prove più importanti, togli i doppioni.
5. Nella finestra: applica il filtro che mostra meglio il risultato e segna con wire_mark i pacchetti che lo provano.
6. Se serve un resoconto lungo, affidalo a wire-relatore.
