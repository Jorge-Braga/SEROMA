# Metodologia de Desenvolvimento e Supervisão — SEROMA

## Filosofia

- **Menos cliques, mais música.**
- **A música é de todos, a criatividade é de cada um.**
- Desenvolvimento incremental, modular, rastreável e verificável em cada entrega.

## Ciclo Controlado por Etapa

1. **Engenharia:** definição de escopo fechado, contratos, arquitetura e critérios de aceitação.
2. **Aprovação:** validação do proprietário (ou execução contínua quando expressamente delegada pelo proprietário).
3. **Implementação:** execução estritamente dentro do escopo, em branch/commits organizados.
4. **Testes e Validação:** execução real de testes automatizados (`cargo test`, `clippy`, `tsc`, `eslint`, `vitest`, `build`) com registro fiel de evidências.
5. **Supervisão e Relatório:** emissão do **RELATÓRIO DE SUPERVISÃO SEROMA** (11 itens obrigatórios) em `docs/reports/`, distinguindo estritamente o que foi **testado em execução**, o que foi **inspecionado estaticamente** e o que exige **validação prática do proprietário** (ex.: audição subjetiva e drag-and-drop em Ableton Live / FL Studio).

## Registro de Exceção de Execução (20/12/2026)

Em 20/12/2026, devido à indisponibilidade temporária do servidor de desenvolvimento do Kimi, o proprietário transferiu formalmente ao Antigravity a execução das etapas planejadas e autorizou o prosseguimento contínuo sem pausas intermediárias de autorização, mantendo todos os padrões de engenharia, testes e relatórios documentados.
