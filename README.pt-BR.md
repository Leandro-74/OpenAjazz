<h1 align="center">OpenAjazz</h1>

<p align="center">
  Backend e CLI open source para Linux, para configurar mouses AJAZZ, começando pelo AJ179 V2 Max.
</p>

<p align="center">
  <a href="README.md">English</a> | <a href="https://github.com/Leandro-74/OpenAjazz/blob/main/README.pt-BR.md">Português</a>
</p>

> ⚠️ Projeto não oficial. Não tem vínculo com a AJAZZ. O protocolo foi obtido por engenharia reversa e pode variar entre modelos e versões de firmware. Use por sua conta e risco.

## Sobre

O OpenAjazz conversa diretamente com a interface HID de configuração dos mouses AJAZZ pelo `hidraw` do Linux. Não precisa do software oficial para Windows, de Wine nem de máquina virtual.

O protocolo fica em uma crate Rust independente. Outros projetos podem usá-lo sem trazer o CLI ou qualquer transporte de dispositivo.

O primeiro dispositivo suportado é o **AJAZZ AJ179 V2 Max**. O projeto está em desenvolvimento ativo. O backend e o CLI vêm primeiro. A interface nativa em iced será adicionada depois que o protocolo for validado no hardware.

## Estado

- [x] Workspace Rust, documentação, CI e regra udev.
- [x] Detecção e informações do dispositivo.
- [x] Estágios/cores de DPI, taxa de polling, sensor e energia pelo cabo USB (valores de DPI brutos; rótulos do sensor provisórios).
- [ ] Iluminação (`0x15` com checksum inválido; ver `docs/PITFALLS.md`).
- [x] Validação de leitura de volta pelo receptor de 2.4 GHz.
- [ ] Interface nativa em iced.

## Recursos

O primeiro marco do backend cobre:

- Detectar o mouse pelo cabo USB ou pelo receptor de 2.4 GHz.
- Ler informações do dispositivo, firmware, sensor, bateria e estado de carga.
- Ler e gravar os estágios de DPI e as cores do indicador.
- Ler e gravar a taxa de polling, o sensor e as opções de energia.
- Confirmar cada gravação com leitura de volta.
- Expor o protocolo como uma biblioteca reutilizável.

## Requisitos

- Linux com `hidraw` e udev.
- Rust 1.88 ou mais recente.
- `pkg-config` ou `pkgconf`.
- Headers de desenvolvimento do libudev: `libudev-dev` no Debian e Ubuntu, `systemd-libs` no Arch Linux.
- AJAZZ AJ179 V2 Max.
  - Receptor de 2.4 GHz: `249a:5c2f`.
  - Cabo USB: `248a:5c2e`, `248a:5d2e` ou `248a:5e2e`.

### Nota para Linux

A interface de configuração é a interface USB 2. Por padrão, ela pertence ao `root`. Instale a regra udev para liberar o acesso para a sessão local ativa.

## Instalação

```bash
git clone https://github.com/Leandro-74/OpenAjazz.git
cd OpenAjazz
cargo build --release
sudo install -Dm755 target/release/openjazzctl /usr/local/bin/openjazzctl
```

Instale a regra udev:

```bash
sudo install -Dm644 packaging/70-openjazz.rules /etc/udev/rules.d/70-openjazz.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Reconecte o mouse ou o receptor depois de carregar a regra.

## Uso

```bash
openjazzctl --help
openjazzctl --version
```

`openjazzctl list` mostra as interfaces HID suportadas sem abrir o dispositivo. `openjazzctl probe` lê as informações do dispositivo sem alterar nenhuma configuração.

```text
$ openjazzctl probe
Device: 249a:5c2f interface 2 (2.4 GHz receiver)
Path:   /dev/hidraw4
Device ID: N625
Firmware bytes: 84 01
Sensor ID: 0x11
Capability byte: 0x01
Charging: no
Battery: 67%
Wireless connected: yes
```

A saída acima omite as linhas do pedido e da resposta brutos.

Para pesquisa do protocolo:

```bash
openjazzctl watch
openjazzctl raw --confirm "10 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00"
```

`raw` aceita exatamente 32 bytes (64 dígitos hexadecimais, com espaços opcionais), valida o checksum e se recusa a rodar sem `--confirm`. `watch` apenas lê relatórios.

Comandos de configuração (gravações conferem o ID do dispositivo e são verificadas por leitura de volta; os valores de DPI são unidades brutas do dispositivo):

- `rate [--set HZ]`: ler ou definir a taxa de polling (125/250/500/1000).
- `dpi` / `dpi-set <estágio> <bruto>` / `dpi-active <estágio>`: ler a tabela de DPI, definir um estágio ou trocar o estágio ativo.
- `dpi-colors` / `dpi-color <estágio> <#rrggbb>`: ler ou definir as cores dos estágios.
- `sensor` / `sensor-set [--lift-off 1|2] [--motion-sync true|false] [--angle-snap true|false]` / `sensor-lod <nível>`: ler ou atualizar os bytes do sensor (rótulos das flags provisórios).
- `power` / `power-set [--sleep-units N] [--wake-on-move true|false] [--light-off-on-idle true|false] [--debounce-ms N]`: ler ou atualizar as opções de energia.
- `buttons`: ler a tabela bruta de botões (sem gravação ainda).

Os comandos de iluminação ainda não foram implementados: a resposta `0x15` falha no checksum neste firmware (ver `docs/PITFALLS.md`).

### Primeira execução

1. Conecte o mouse pelo cabo USB ou pelo receptor de 2.4 GHz.
2. Instale a regra udev e reconecte o dispositivo.
3. Rode `openjazzctl probe`.
4. Mova o mouse se o receptor informar que ele está dormindo.

## Estrutura do projeto

```text
OpenAjazz/
├── crates/
│   ├── openjazz-protocol/  # protocolo puro, sem I/O
│   ├── openjazz-core/      # transporte HID e API do dispositivo
│   └── openjazzctl/        # CLI de diagnóstico
├── docs/                   # arquitetura, protocolo e notas de engenharia reversa
├── packaging/              # regra udev
└── .github/workflows/      # CI
```

## Como funciona

A interface de configuração é a interface USB 2, tanto no cabo quanto no receptor. Ela usa relatórios de 32 bytes sem report ID. O último byte é um checksum.

O receptor repassa os comandos para o mouse. Ele só responde algumas consultas enquanto o mouse está acordado. O CLI tenta de novo quando a resposta vem vazia e pede para você mover o mouse quando necessário.

As notas completas do protocolo estão em [`docs/PROTOCOL.md`](docs/PROTOCOL.md). O método de captura e as evidências estão em [`docs/REVERSE_ENGINEERING.md`](docs/REVERSE_ENGINEERING.md). O procedimento de captura no Windows está em [`docs/CAPTURE_GUIDE.md`](docs/CAPTURE_GUIDE.md).

## Trabalhos anteriores

A pesquisa do protocolo é conferida com trabalhos públicos:

- [`Rockeyxx/aj179-linux`](https://github.com/Rockeyxx/aj179-linux) (MIT), com um documento detalhado do protocolo.
- [`Geovane2dd/Ajazzy`](https://github.com/Geovane2dd/Ajazzy) (GPL-3.0), testado no AJ179 V2 MAX.

O OpenAjazz é uma implementação independente. Nenhum código ou texto de documentação GPL é copiado. Veja [`docs/adr/0002-prior-art-and-license.md`](docs/adr/0002-prior-art-and-license.md).

## Problemas comuns

- **Permissão negada em `/dev/hidraw*`**: instale a regra udev, recarregue as regras e reconecte o dispositivo.
- **Dispositivo não encontrado**: confira no `lsusb` se aparece `249a:5c2f` ou um dos IDs do cabo. Tente outra porta USB.
- **O receptor não responde**: mova o mouse para acordá-lo e rode o comando de novo.
- **Valores inesperados**: feche o software oficial, que pode gravar configurações ao mesmo tempo, e rode `openjazzctl info` novamente.

## Contribuindo

Encontrou um bug ou tem uma ideia? Abra uma [issue](https://github.com/Leandro-74/OpenAjazz/issues) ou envie um pull request.

Mantenha o texto público em inglês e rode as verificações antes de enviar mudanças.

## Licença

Este projeto usa a licença MIT. Veja o arquivo [LICENSE](LICENSE) para os detalhes.
