# Basike BA-KEY391 — Protocolo (`CDevG5KB`)

Notas verificadas em hardware real (`VID=0x258a`, `PID=0x019d` cabo USB e `PID=0x0150` dongle 2.4 GHz) usando Wireshark + USBPcap no Windows.

## Enquadramento USB (cabo `258a:019d`)

- Interface `usage_page=0xff02, usage=0x0002`, HID Feature Report `0x09`, **520 bytes** (`8B header + 512B payload`).
- **Header (sem checksum em `buf[1]`):** `[0x09, cmd_id, sub_cmd, 0x00, packet_total, packet_index, len_lo, len_hi]`

| `cmd_id` | Direção | Descrição |
|---|---|---|
| `0x03` | TX | Grava mapa de teclas (512 bytes = 128 slots × 4 bytes, trailer `5a a5`) |
| `0x04` | TX | Grava configuração RGB onboard (128 bytes, trailer `5a a5`) |
| `0x05` | TX | Grava macro (`04 00 <inner_len_u16_le> <name_len> <UTF-16LE> 00 00 00` + eventos 4B `[hid_usage, is_up(0x00/0x80), delay_hi, delay_lo]`) |
| `0x08` | TX | Stream RGB ao vivo via USB (`126 × [R, G, B]`, 378 bytes) |
| `0x0b` | TX | Sincroniza relógio/data da tela TFT (`18 00 00 <ano_le> <mês> <dia> <hora> <min> <seg> <dow> 08 60 1b`, 14 bytes) |
| `0x0c` | TX | Bloco de dados da tela TFT (127 pacotes: 126 × 512B + 1 × 288B = **64.800 bytes** RGB565 Big-Endian `240×135`) |
| `0x0d` | TX | Início (`40 01 00 00 00`) e fim (`00 01 00 00 00`) do envio de imagem para a tela TFT |
| `0x84` | RX | Lê bloco RGB onboard (136 bytes = `8B header + 128B cfg`, trailer `5a a5`) |

## Enquadramento 2.4 GHz (dongle `258a:0150`)

- Output Report `0x13`, **20 bytes**, checksum em `buf[19] = sum(buf[0..19]) & 0xff`.
- `13 05 01` → retorna ID do dispositivo (`00 00 00 00 51`).
- `13 44 00/01` → lê o mesmo bloco de 128 bytes do RGB (flag de leitura `0x40` em vez de `0x80`, 10 pacotes terminando em `5a a5`).

## Formato do slot de tecla (`0x03`)

Cada tecla ocupa **4 bytes** `[flag, tipo, extra, hid_usage]`:
- Tecla comum: `[0x00, 0x00, 0x00, hid_usage]`
- Modificador: `[0x00, mod_bit, 0x00, 0x00]` (`LCtrl=0x01`, `LShift=0x02`, `LAlt=0x04`, `LGui=0x08`, `RShift=0x20`, `RAlt=0x40`)
- Macro: `[0x03, 0x01, macro_id, 0x00]`
- Consumidor/knob: `[0x07, 0x00, 0x00, usage]`
