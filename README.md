# Idle Companion

App de desktop que lê o que o seu jogo idle já mostra no navegador e diz o que fazer agora: o que equipar, onde gastar pontos, quando ir ao Ornn e onde caçar. O primeiro jogo é o [Legends Idle](https://legendsidle.lol).

- **Só leitura.** Não clica, não envia comandos, não altera tráfego, não pede senha e não lê cookies.
- **Local.** Tudo fica em um arquivo SQLite no seu computador. Não há conta, nuvem ou IA.
- **Sem número inventado.** O que foi medido, o que é estimativa e o que falta aparecem separados.

> Projeto independente, sem vínculo com o Legends Idle. O jogo não tem API oficial nem política pública sobre ferramentas de terceiros: use por sua conta e confira com os desenvolvedores.

## Instalar

Ainda não há instaladores publicados. Compile a partir do código.

Pré-requisitos: [Rust](https://rustup.rs) 1.90+, Node 22+, pnpm 11 e as [dependências do Tauri](https://tauri.app/start/prerequisites/) do seu sistema.

```bash
pnpm install
pnpm dev       # abre o app em modo de desenvolvimento
pnpm bundle    # gera o app instalável em target/release/bundle
```

## Conectar o jogo

1. No app, abra **Conhecimento** e clique em **Baixar base** (cerca de um minuto).
2. Em **Conexão**, clique em **Instalar ponte**.
3. Clique em **Abrir pasta da extensão**. Em `chrome://extensions`, ligue o **Modo do desenvolvedor**, clique em **Carregar sem compactação** e escolha essa pasta.
4. Abra ou recarregue o jogo. Os dados chegam em segundos.
5. Abra a mochila uma vez (tecla **I**). O jogo pede baú, materiais, itens e talentos de todo o time, e o app lê junto.

Nada precisa ser digitado. A ficha de atributos completa só existe para o campeão **em foco**; a dos outros é calculada pela wiki e aparece assim até você passar por eles no jogo.

Funciona em Chrome, Edge, Brave e Chromium (116+). Sem conexão, use **Importar arquivo** ou **Ver demonstração**.

### O que a extensão pode fazer

| Permissão | Para quê |
|---|---|
| Página `legendsidle.lol/jogar` | Ler uma cópia das respostas que o próprio jogo pede (`/api/me`, `/api/champions`, `/api/missions`, `/api/idle/claim` e, com a mochila aberta, `/api/bank`, `/api/inventory/champion/…` e `/api/trees/…/pve`) |
| `nativeMessaging` | Entregar os dados ao app, sem abrir porta de rede |
| `storage` | Lembrar se você pausou a leitura |

As imagens de itens, campeões e zonas vêm da wiki pública, sob demanda, e ficam só no seu computador. Este repositório não contém arte do jogo.

Uma lista de campos permitidos é aplicada dentro da página. E-mail, chat, amigos e o estado do simulador do jogo são descartados ali, e o id da conta vira um código irreversível. Para remover tudo: **Conexão > Remover**, exclua a extensão e, em **Configurações**, exclua o perfil.

## Seus dados

| Sistema | Pasta |
|---|---|
| macOS | `~/Library/Application Support/idle-companion` |
| Windows | `%APPDATA%\idle-companion` |
| Linux | `~/.local/share/idle-companion` |

**Configurações** permite exportar um perfil para JSON, excluir e limitar o histórico. O arquivo exportado pode ser importado em outro computador.

## Limitações

- Dano, resistência e ganhos são estimativas. Passivas e ativas de itens não são calculadas e aparecem como "fora da conta".
- A ordem de talentos é uma heurística, não um ótimo comprovado.
- Baú, materiais e talentos dos campeões fora de foco só atualizam quando você abre a mochila.
- XP e ouro por hora são medidos só para o campeão em foco, com a aba aberta.
- Se o jogo mudar o formato das respostas, a parte afetada para de atualizar e aparece em **Conexão**.

## Desenvolver

```bash
pnpm dev:web      # interface no navegador contra o backend Rust real
pnpm contracts    # regenera os tipos TypeScript a partir do Rust
cargo test --workspace && pnpm test
pnpm lint && pnpm typecheck
```

`IDLE_COMPANION_DB=/caminho/teste.db` troca o arquivo de dados, útil para não misturar com os seus.

- [Arquitetura](docs/architecture.md)
- [Como registrar outro jogo](docs/adding-a-game.md)
- [Legends Idle: integração](docs/legends-idle/integration-discovery.md), [conhecimento](docs/legends-idle/knowledge-coverage.md), [fórmulas](docs/legends-idle/formula-coverage.md)
- [Checklist](docs/tasks.md)
