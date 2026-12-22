# Basike BA-KEY391 — Protocolo (`CDevG5KB`)

Notas verificadas em hardware real (`VID=0x258a`, `PID=0x019d` cabo USB e `PID=0x0150` dongle 2.4 GHz) usando Wireshark + USBPcap no Windows.

## Enquadramento USB (cabo `258a:019d`)

- Interface `usage_page=0xff02, usage=0x0002`, HID Feature Report `0x09`, **520 bytes** (`8B header + 512B payload`).
- **Header (sem checksum em `buf[1]`):** `[0x09, cmd_id, sub_cmd, 0x00, packet_total, packet_index, len_lo, len_hi]`

| `cmd_id` | Direção | Descrição |
|---|---|---|
| `0x03` | TX | Grava mapa de teclas (512 bytes = 128 slots × 4 bytes, trailer `5a a5`) |
| `0x04` | TX | Grava configuração RGB onboard (128 bytes, trailer `5a a5`) |
| `0x05` | TX | Grava macro (`04 00 <inner_len_u16_le> <name_len> <UTF-16LE>` + eventos 4B `[is_up(0x00/0x80), delay_hi, delay_lo, hid_usage]`) |
| `0x08` | TX | Stream RGB ao vivo via USB (`126 × [R, G, B]`, 378 bytes) |
| `0x0b` | TX | Sincroniza relógio/data da tela TFT (`18 00 00 <ano_le> <mês> <dia> <hora> <min> <seg> <dow> 08 60 1b`, 14 bytes) |
| `0x0c` | TX | Bloco de dados da tela TFT; aqui o **índice do pacote vai no byte 4** e o byte 5 fica em `00` (127 pacotes: 126 × 512B + 1 × 288B = **64.800 bytes** RGB565 Big-Endian `240×135`) |
| `0x0d` | TX | Início (`40 01 00 00 00`) e fim (`00 01 00 00 00`) do envio de imagem para a tela TFT |
| `0x84` | RX | Lê bloco RGB onboard (136 bytes = `8B header + 128B cfg`, trailer `5a a5`) |
| `0x83` / `0x85` | RX | Leitura do mapa de teclas e das macros, no mesmo formato da gravação. O teclado corta o tamanho da resposta (cabeçalho + dados) para 8 bits, então o máximo é pedir `f7 00` (247 bytes, 61 teclas). Os bytes 3, 4 e 5 do cabeçalho não mudam a resposta. No `0x83`, o byte 2 igual a `01` devolve a camada do FN; `80` devolve essa camada a partir do byte 120. O software do Windows não aparece usando esses comandos nas capturas |

### Confirmação dos pacotes da tela

A cada `0x0d` e `0x0c`, o teclado responde em cerca de 70 ms com o input report `09 0a 06 01 <byte 4 do pacote>`. O Windows só envia o próximo pacote depois da resposta e espera mais 130 ms entre a resposta do início e o primeiro bloco. As outras gravações são confirmadas com `09 0a 06 00 02`.

## Bloco de iluminação (`0x84` / `0x04`)

Conferido com a leitura de um teclado restaurado de fábrica e com uma captura do Windows, em que mudar a velocidade do efeito `5` altera só o byte `0x43`:

- `0x0a`: efeito ativo (`0x0b` de fábrica).
- `0x38 + 2 × efeito`: `[brilho, velocidade << 4 | cor]` de cada efeito (`14 17` de fábrica; cor `7` = arco-íris). A posição do efeito `0` (desligado) guarda `ff ff`.
- `0x7e`: trailer `5a a5`.

Os outros bytes têm função desconhecida e são preservados. O executável do Windows tem um segundo formato (`FillCfg_LowDaly`: efeito em `0x21`, tabela em `0x53`), que não serve para este teclado: nessas posições há outros valores.

## Enquadramento 2.4 GHz (dongle `258a:0150`)

- Output Report `0x13`, **20 bytes**, checksum em `buf[19] = sum(buf[0..19]) & 0xff`.
- `13 05 01` → retorna ID do dispositivo (`00 00 00 00 51`).
- **Não aceita configuração:** o dongle recusa o Feature Report `0x09` (`Broken pipe` no Linux), e o software oficial também exige o cabo.
- `13 44 00/01` → lê o mesmo bloco de 128 bytes do RGB (flag de leitura `0x40` em vez de `0x80`, 10 pacotes terminando em `5a a5`).

## Formato do slot de tecla (`0x03`)

Cada tecla ocupa **4 bytes** `[flag, tipo, extra, hid_usage]`:
- Tecla comum: `[0x00, 0x00, 0x00, hid_usage]`
- Modificador: `[0x00, mod_bit, 0x00, 0x00]` (`LCtrl=0x01`, `LShift=0x02`, `LAlt=0x04`, `LGui=0x08`, `RShift=0x20`, `RAlt=0x40`)
- Macro: `[0x03, 0x01, repetições, 0x00]`. Com `3`, um toque digita a macro três vezes; o Windows grava `1`
- Consumidor/knob: `[0x07, 0x00, 0x00, usage]`

## Macros: o que falta descobrir

O payload do `0x05` não diz qual macro está sendo gravada, e só há captura com **uma** macro. O app trata o teclado como se guardasse só a última gravada.

Hipótese: os 4 primeiros bytes (`04 00 <len>`) são um diretório de pares `[offset, tamanho]`, com uma única entrada, e `04 00` é o offset onde a macro começa. Com duas macros, o diretório teria 8 bytes e todas iriam no mesmo envio, e o último byte da tecla (`00` nas capturas) poderia ser o índice da macro. Para confirmar, grave duas macros pelo software do Windows e capture o `0x05`. O `0x85` devolve a macro como foi gravada, começando por esse diretório:

```bash
flatpak run --command=basike-probe io.github.josercerq.LogiBasike
```

Sem argumentos, ele só lê; não grava nada no teclado.

Para testar a hipótese sem a captura, `two-macros` **grava** no teclado duas macros, no lugar da atual, e troca duas teclas: `V` deve digitar `aaa`, e `B`, `bbb`. As outras teclas ficam como o app as salvou. Para desfazer, restaure uma tecla qualquer em `Mapeamento` (o app regrava o mapa inteiro) e grave a macro de novo:

```bash
flatpak run --command=basike-probe io.github.josercerq.LogiBasike two-macros
```
