# LogiBasike

Fork de conflito mínimo do [OpenLogi](https://github.com/AprilNEA/OpenLogi) que adiciona suporte nativo no Linux ao teclado mecânico **Basike BA-KEY391** (`Ba-YEK391`, firmware SinoWealth / BeiYing / `CDevG5KB`) na mesma janela principal e estética do **Logitech MX Master 3S**.

> O driver HID++ upstream (`openlogi-hidpp`) permanece intacto. Todo o suporte ao Basike está isolado em `crates/logibasike-basike/` e `crates/openlogi-desktop/src/features/basike/`, e só o `openlogi-agent` (`crates/openlogi-agent/src/basike.rs`) acessa o teclado.

## O que funciona

- **Galeria unificada:** o Basike BA-KEY391 aparece em todos os modos de visualização (`Grade`, `Lista` e `Carrossel`).
- **Mapeamento de teclas (ABNT2):**
  - Mapa clicável calibrado diretamente sobre a foto oficial do teclado (incluindo o knob)
  - Destaque visual por cor: padrão (azul claro), modificada (azul forte) e selecionada (verde)
  - Clique novamente para desselecionar
  - Seletor completo em layout ABNT2 com suporte a teclas comuns, navegação, F1–F12, mídia, macros e desativação
  - Inspetor exibe **Tecla original** e **Função atual** ao vivo, com **Restaurar esta tecla** e **Restaurar padrão ABNT2**
  - Gravação direta na memória interna (`0x03`, 512 bytes, trailer `5a a5`) — persiste no dual boot com Windows
- **Iluminação RGB:**
  - 15 efeitos reais mapeados (`Single Color`, `Respire`, `Rainbow`, `Flash Away`, `Raindrops`, `Rainbow Wheel`, `Explode Away`, `Stars Twinkle`, `Retro Snake`, `Neon Stream`, `Reaction`, `Sine Wave`, `Rotating Windmill`, `Colorful Waterfall`, `Off`)
  - Prévia animada ao vivo em cima da foto do teclado (acompanha modo, cor, brilho, velocidade e toggle `Arco-íris`)
  - Gravação segura *read-modify-write* (`0x84 → 0x04`) preservando o trailer `5a a5` e os bytes não relacionados
  - Prévia de cor sólida ao vivo via USB (`0x08`)
- **Telinha TFT (`240×135` RGB565 Big-Endian):**
  - Sincronização de data e hora (`0x0b`)
  - Upload nativo em Rust puro (sem dependências externas) de imagens **PNG, JPG, WebP, BMP e GIF** (`0x0d → 127× 0x0c → 0x0d`, somente via cabo USB)
- **Editor de Macros:**
  - Visual estilo iCUE: clique direto nas teclas da foto do teclado para montar a sequência
  - Timeline numerada com ação (`↓ Aperta` / `↑ Solta`), tecla e delay (`20 / 50 / 100 / 250 ms`)
  - Lista de macros salva no computador, com **+ Nova**, **Renomear...** e **Apagar**
  - Gravação direta na memória interna (`0x05`) e vínculo a qualquer tecla via `Mapeamento`

## Limitações conhecidas

- **Configuração só pelo cabo:** o teclado recusa RGB, teclas, macros e tela pelo dongle 2.4 GHz, assim como no software oficial do Windows.
- **Bateria via USB / 2.4 GHz:** o firmware do BA-KEY391 não expõe a porcentagem de bateria pelo cabo (`258a:019d`) nem pelo dongle 2.4 GHz (`258a:0150`) — o próprio software oficial do Windows não exibe nível de bateria.
- **Mapa de teclas:** o app ainda não lê o mapa do teclado, que só entrega a primeira metade dele. Ele parte do último mapa que gravou (salvo em `basike.json`, na pasta de configuração), então trocas feitas no Windows depois disso são sobrescritas no próximo remapeamento.
- **Uma macro por vez:** o teclado fica só com a última macro gravada, e toda tecla vinculada dispara essa. O formato para gravar mais de uma ainda não foi confirmado. Detalhes no `PROTOCOL.md`.
- **Rotação do knob:** o giro horário/anti-horário exibe `[ses+]`/`[ses-]` e é tratado localmente pelo firmware da telinha.
- **Alternância relógio/imagem na tela TFT:** feita diretamente pelo knob do teclado (o comando `0x0b` continua atualizando a hora em segundo plano).

## Versão de testes

A cada correção, o GitHub compila o Flatpak e troca o arquivo da pré-release [`testes`](https://github.com/josercerq/logibasike/releases/tag/testes). O mesmo comando instala e atualiza:

```bash
curl -fL -o /tmp/logibasike.flatpak https://github.com/josercerq/logibasike/releases/download/testes/logibasike-x86_64.flatpak &&
  flatpak install --user -y --or-update /tmp/logibasike.flatpak
```

Para gerar um relatório do teclado (só leitura, com o cabo USB conectado):

```bash
flatpak run --command=basike-probe io.github.josercerq.LogiBasike 2>&1 | tee ~/basike-log.txt
```

## Permissões `udev` (Linux)

As regras do Basike vão junto com as do OpenLogi, em [`packaging/linux/udev/70-openlogi.rules`](packaging/linux/udev/70-openlogi.rules). Com o Flatpak instalado:

```bash
flatpak run --command=cat io.github.josercerq.LogiBasike \
  /app/share/openlogi/udev/70-openlogi.rules |
  sudo tee /etc/udev/rules.d/70-openlogi.rules >/dev/null
sudo udevadm control --reload-rules && sudo udevadm trigger
```

O número `70` importa: o `uaccess` só funciona em arquivos lidos antes do `73-seat-late.rules`. Se você criou o `99-basike-ba-key391.rules` da v0.1.0, apague-o: ele liberava o teclado para qualquer usuário e processo da máquina.

## Início com o sistema

O LogiBasike registra o `openlogi-agent` para iniciar junto com a sessão. No Flatpak, o registro é feito pelo portal do sistema, que cria `~/.config/autostart/io.github.josercerq.LogiBasike.desktop`. A opção fica nas configurações do aplicativo, e desativá-la remove o arquivo.

Se você criou manualmente uma entrada para o agent, apague-a.

## Como compilar e executar

```bash
cargo build -p openlogi-desktop -p openlogi-agent -p openlogi-overlay
./target/debug/openlogi-desktop ; pkill -f openlogi-agent 2>/dev/null || true
```

Para gerar e instalar o Flatpak:

```bash
flatpak run org.flatpak.Builder --user --install --force-clean \
  build packaging/linux/flatpak/io.github.josercerq.LogiBasike.yml
```

## Protocolo

Veja os detalhes técnicos capturados via Wireshark + USBPcap em [`crates/logibasike-basike/PROTOCOL.md`](crates/logibasike-basike/PROTOCOL.md).

---

> Fork baseado no [OpenLogi](https://github.com/AprilNEA/OpenLogi). Leia o README original em [`OPENLOGI_README.md`](OPENLOGI_README.md).
