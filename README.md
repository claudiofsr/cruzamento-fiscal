# cruzamento-fiscal

Ferramenta em Rust que **cruza a EFD Contribuições com os Documentos Fiscais Eletrônicos** (NF-e, CT-e e demais modelos), retém num único CSV apenas as linhas de interesse da auditoria, aponta as chaves faltantes para pesquisa no ReceitaNet-BX e **enriquece o CSV cruzando informações entre CT-es e NF-es**.

Em uma frase: *"quais documentos a EFD cita, o que falta baixar e o que os CT-es e NF-es revelam uns sobre os outros?"*

O `read-xml` permanece separado como extrator de arquivos XMLs.

## Sumário

1. [Visão geral do pipeline](#1-visão-geral-do-pipeline)
2. [Conceitos básicos: chave de acesso e retenção](#2-conceitos-básicos-chave-de-acesso-e-retenção)
3. [Como funciona o DSU e por que separar por `ModeloDoc`](#3-como-funciona-o-dsu-e-por-que-separar-por-modelodoc)
4. [Enriquecimento CT-e / NF-e e regra de NCM](#4-enriquecimento-cte--nfe-e-regra-de-ncm)
5. [Limites `--max-char`, `--max-info` e `--max-item`](#5-limites---max-char---max-info-e---max-item)
6. [Uso da CLI e opções](#6-uso-da-cli-e-opções)
7. [Arquivos gerados](#7-arquivos-gerados)
8. [Arquitetura, garantias e validação](#8-arquitetura-garantias-e-validação)

## 1. Visão geral do pipeline

```text
  XMLs (.zip / .xml)
        │
        ▼
  read-xml -catbr --collapse-spaces
        │  gera documentos_fiscais-ctes.csv e documentos_fiscais-nfes.csv (56 colunas, ";")
        ▼
  cruzamento-fiscal -e "Info do Contribuinte EFD Contribuicoes.csv"
        ├─ [1/5] Carrega correlações (colunas 1 e 2 dos CT-es) e monta o grafo DSU
        ├─ [2/5] Lê a EFD ("|"), sanea DV inválido (55/57) e expande o filtro pelo grafo
        ├─ [3/5] Retém linhas em paralelo (Rayon) e consolida sem duplicatas (BLAKE3)
        ├─ [4/5] Exibe cobertura por modelo e exporta faltantes em blocos de 999 (.txt)
        └─ [5/5] Enriquece em duas passagens (CT-e <-> NF-e) no CSV final
```

Também é possível executar **somente a etapa `[5/5]`** sobre um CSV consolidado já existente usando `cruzamento-fiscal -d arquivo.csv`.

## 2. Conceitos básicos: chave de acesso e retenção

### 2.1 Chave de acesso (44 caracteres)

Cada documento eletrônico possui uma chave de 44 caracteres compatível com **CNPJ numérico e alfanumérico (NT 2026.004 / IN RFB 2.229/2024)**:

```text
UF  AAMM  CNPJ/CPF(14)  MOD  SERIE  NUMERO  TIPO+CODIGO  DV
2   4     14            2    3      9       1+8          1
```

* `MOD` (posições 21 e 22) identifica o modelo (`ModeloDoc`, Tabela 4.1.1 SPED/DF-e): `55` NF-e, `57` CT-e, `58` MDF-e, `65` NFC-e, `66` NF3e, `67` CT-e OS etc.
* `DV` é validado por **Módulo 11** (`ASCII - 48`).
* **Saneamento seletivo:** chaves da EFD de modelo `55` ou `57` com DV incorreto são removidas do filtro e gravadas em `chaves_invalidas-nfe.txt` / `chaves_invalidas-cte.txt`. Chaves de outros modelos permanecem no filtro mesmo com DV divergente, pois a EFD é a fonte da verdade do universo auditado.
* **Saída padronizada:** todas as chaves gravadas saem com 44 caracteres em caixa alta, **sem aspas e sem apóstrofos**.

### 2.2 Retenção de linhas vs chave "encontrada"

Nos CSVs de Documentos Fiscais (56 colunas, delimitador `;`):

* **Coluna 1** (`Chave da Nota Fiscal Eletrônica : NF Item (Todos)`): chave **própria** da linha.
* **Coluna 2** (`Inf. NFe - Chave de acesso da NF-e : ConhecimentoInformacaoNFe`): chaves **correlacionadas** extraídas das tags do XML pelo `read-xml`.

Uma linha é **retida** quando a chave da Coluna 1 está no filtro **ou** alguma chave da Coluna 2 está no filtro. Porém, uma chave só conta como **encontrada** se constar na **Coluna 1** de alguma linha (a Coluna 2 apenas traz contexto/correlação).

## 3. Como funciona o DSU e por que separar por `ModeloDoc`

### 3.1 A lógica do algoritmo (DSU / *Union-Find*)

O **DSU (*Disjoint-Set Union*)** agrupa documentos em **componentes conexas** usando a ideia simples de *"líder de turma"*:

1. No início, cada documento forma um grupo próprio e é o líder de si mesmo (`parent[i] = i`).
2. Quando dois documentos **do mesmo modelo** possuem vínculo declarado no XML (ex.: CT-e complementar citando o CT-e original), ocorre uma união (`union`): os dois grupos dão as mãos sob um único líder (usando união por *rank* para manter a árvore rasa).
3. Se `CT-e A` liga com `CT-e B` e `CT-e B` liga com `CT-e C`, a busca iterativa pelo líder (`find` com compressão de caminho) descobre que `A`, `B` e `C` pertencem ao **mesmo grupo `{A, B, C}`**, em tempo quase constante `O(α(V))` e memória linear `O(V)`, sem recursão e sem materializar cliques quadráticos `O(k²)`.

### 3.2 Exemplo simples com chaves fictícias

Considere 3 CT-es (modelo `57`) e 2 NF-es (modelo `55`):

```text
35260700000000000100570010000000011000000010  (CT-e A) ── transporta ──> ...55...0001 (NF-e 1)
   │
   └── complementar: 35260700000000000100570010000000021000000020 (CT-e B)
                          │
                          └── substituto: ...57...0003 (CT-e C) ──> ...55...0002 (NF-e 2)

Resultado no grafo:
  Componente DSU (modelo 57): {CT-e A, CT-e B, CT-e C}
  NF-es ligadas ao grupo:     {NF-e 1, NF-e 2}
  Importante: NF-e 1 e NF-e 2 NÃO são correlatas entre si!
```

* Se a EFD citar apenas a `NF-e 1`, entram no filtro os CT-es `{CT-e A, CT-e B, CT-e C}` (toda a cadeia do frete), mas **não** entra a `NF-e 2` (nota irmã de outro cliente/operação no mesmo caminhão).

### 3.3 Utilidade da separação por `ModeloDoc` e comparação com o mundo real

No mundo real das operações fiscais, existem duas relações distintas que **não** podem ser confundidas:

* **Mesmo modelo (`57 <-> 57`) = equivalência logística/fiscal:** um CT-e original, seu complementar de valor, substituto ou de anulação referem-se à **mesma prestação de serviço de transporte**. Unir esses CT-es no DSU faz sentido porque a carga vinculada a um pertence à cadeia dos demais.
* **Modelos distintos (`57 -> 55`, `58 -> 57`, `57 <-> 67`) = associação, não equivalência:**
  * Um único caminhão (`CT-e 57`) transporta carga fracionada com várias `NF-e 55` de remetentes, destinatários e operações sem nenhuma relação entre si.
  * Um `MDF-e 58` agrupa vários CT-es e NF-es de uma mesma viagem. Se o DSU unisse modelos diferentes, todas as operações do manifesto ou da carga fracionada colapsariam numa única componente falsa.

Se o DSU unisse modelos distintos, ocorreria um **efeito bola de neve**: notas sem nenhuma relação herdariam CT-es de terceiros, inflando valores de frete, propagando NCM/metadados errados e gerando falsos faltantes para o ReceitaNet-BX. Por isso, o DSU exige `v_key.modelo() == u_key.modelo()`, enquanto ligações entre modelos diferentes permanecem apenas como **arestas de associação** no grafo.

**Confiabilidade e ressalvas na auditoria:** o algoritmo é determinístico e nunca inventa vínculos fora do XML. Ainda assim, o auditor deve considerar os dados de origem: eventuais erros de preenchimento no XML pelo emitente, XMLs ainda não baixados (listados nos `.txt` de faltantes) e casos raros de redespacho/subcontratação que consolidam múltiplos embarques — motivo pelo qual o CSV enriquecido explicita todas as chaves e valores somados.

## 4. Enriquecimento CT-e / NF-e e regra de NCM

O enriquecimento ocorre em **duas passagens** sobre o CSV consolidado, ignorando documentos cancelados (`Cancelada = Sim`) e desconsiderando itens com valor absoluto menor que `0.00005` nos cálculos monetários (mas preservando suas correlações):

### 4.1 O que vai para as linhas de NF-e (modelo `55`)

* `Inf. NFe - Chave de acesso da NF-e`: resumo ordenado decrescentemente por valor com todas as chaves de CT-es relacionados e a soma do frete (`NFe: <chave>, N CTes: [...] de valor total = X.XX`).
* **16 colunas do CT-e** (remetente, tomador, início/término do percurso, destinatário, local de entrega, natureza da operação, observações gerais e CFOP): recebem `[Info do CT-e: <valor>]`.

### 4.2 O que vai para as linhas de CT-e (modelo `57`)

* `Inf. NFe - Chave de acesso da NF-e`: resumo ordenado decrescentemente por valor com todas as NF-es transportadas e a soma dos valores (`CTe: <chave>, N NFes: [...] de valor total = X.XX`).
* **9 colunas textuais da NF-e** (contribuinte, participante, observações, DI, CFOP, mercadoria, descrição NCM, CST COFINS e CST PIS): recebem `[Info da NF-e: <valor>]`.
* **Regra de `Código NCM : NF Item (Todos)` (auditoria de fretes):**
  O XML do CT-e não traz NCM próprio de mercadoria, mas na auditoria de PIS/COFINS sobre fretes (insumo, revenda, monofásico, alíquota zero, ST) é essencial saber qual mercadoria está sendo transportada. Por isso:
  * A coluna `Código NCM` do CT-e é sobrescrita pelos **8 dígitos do NCM do item de maior valor entre todos os itens com NCM válido de todas as NF-es correlacionadas** (coluna limpa para filtros e `PROCV`/SQL). É uma **seleção de item**, não uma soma; empate de valor resolve-se pela ordenação das NF-es (valor máximo do item, valor total, chave).
  * NCM válido = exatamente **8 dígitos com ao menos um diferente de zero**. Item com NCM ausente, zerado ou malformado não participa da escolha, mas não descarta os demais itens da mesma NF-e.
  * Se nenhum item de nenhuma NF-e correlacionada tiver NCM válido, o valor original do CT-e é mantido intacto.
* **Ranking `[Top NCMs: ...]` em `Descrição NCM : NF Item (Todos)`:**
  Logo ao lado de `Código NCM`, a coluna `Descrição NCM` dos CT-es consolida (soma) os valores **por NCM válido** entre todos os itens de todas as NF-es ligadas ao CT-e, ordenados do maior para o menor valor, no formato:
  ```text
  [Top NCMs: 84713019 = R$ 68000.00 (68.00%); 84145110 = R$ 22000.00 (22.00%); 39269090 = R$ 10000.00 (10.00%)]
  ```
  Quando ainda houver espaço dentro de `--max-char`, os `[Info da NF-e: ...]` com a descrição textual do NCM são anexados em seguida.

## 5. Limites `--max-char`, `--max-info` e `--max-item`

| Parâmetro | Padrão | O que controla | Onde se aplica |
| :-- | :-- | :-- | :-- |
| `--max-char` | `3000` | Limite máximo de caracteres por célula ao enriquecer | **Todas** as colunas com `[Info do CT-e: ...]`, `[Info da NF-e: ...]` e `[Top NCMs: ...]` |
| `--max-info` | `10` | Quantidade máxima de **documentos correlacionados** (CT-es ou NF-es) injetados por linha | Todas as 16 colunas de `[Info do CT-e: ...]` e 9 colunas de `[Info da NF-e: ...]` |
| `--max-item` | `10` | Quantidade máxima de **NCMs** exibidos no ranking `[Top NCMs: ...]` | Coluna `Descrição NCM : NF Item (Todos)` nas linhas de CT-e |

*Nota:* a coluna `Inf. NFe - Chave de acesso da NF-e` sempre lista todas as chaves correlacionadas (para não omitir vínculos), e `Código NCM` sempre traz apenas os 8 dígitos do NCM líder.

## 6. Uso da CLI e opções

```bash
cargo build --release
cargo install --path .

# Exibir exemplos completos direto no terminal
cruzamento-fiscal -X

# 1. Pipeline completo padrão (filtra EFD x Docs, exporta faltantes e enriquece o consolidado final)
cruzamento-fiscal -e "Info do Contribuinte EFD Contribuicoes.csv"

# 2. Pipeline completo preservando também o CSV bruto antes do enriquecimento (*.enriquecido.csv)
cruzamento-fiscal -ne "Info do Contribuinte EFD Contribuicoes.csv"

# 3. Pipeline completo lendo CSVs de outra pasta (-D) com detalhamento completo (-c -E -k -v)
cruzamento-fiscal -c -e "efd/Info do Contribuinte EFD Contribuicoes.csv" -D "./csvs_xml" -E -k -v

# 4. Somente cobertura e exportação de chaves ausentes (até 999 por .txt), sem gravar CSV (-A -e)
cruzamento-fiscal -A -e "Info do Contribuinte EFD Contribuicoes.csv"

# 5. Filtragem e exportação de faltantes gerando o CSV bruto sem enriquecer (-s -e)
cruzamento-fiscal -s -e "Info do Contribuinte EFD Contribuicoes.csv"

# 5. Somente enriquecimento sobre um CSV consolidado já existente (-d):
cruzamento-fiscal -d  "ZZZ-000000-Info da Receita sobre o Contribuinte.csv"   # pergunta antes de sobrescrever
cruzamento-fiscal -a -d "ZZZ-000000-Info da Receita sobre o Contribuinte.csv"   # sobrescreve automaticamente
cruzamento-fiscal -n -d "ZZZ-000000-Info da Receita sobre o Contribuinte.csv"   # gera só *.enriquecido.csv

# 6. Personalizando limites de enriquecimento (-m max-char, -i max-info, -t max-item)
cruzamento-fiscal -e "Info do Contribuinte EFD Contribuicoes.csv" -m 5000 -i 15 -t 5
```

| Opção | Padrão | Descrição |
| :-- | :-- | :-- |
| `-e, --efd-path <ARQUIVO>` | *(ou `-d`)* | CSV da EFD Contribuições (`\|`): executa pipeline completo (etapas 1 a 5) |
| `-d, --doc-path <ARQUIVO>` | *(ou `-e`)* | CSV consolidado de Documentos Fiscais (`;`, 56 colunas): executa só enriquecimento |
| `-D, --dir <PASTA>` | `.` | Diretório onde buscar `documentos_fiscais-{ctes,nfes}.csv` e gravar saídas |
| `-s, --sem-enriquecer` | `false` | No fluxo `-e`, para após exportação de faltantes sem enriquecer |
| `-A, --chaves-ausentes` | `false` | Só apura cobertura e exporta ausentes (até 999 por `.txt`), sem gravar CSV |
| `-a, --atualizar-origem` | `false` | Substitui automaticamente o arquivo original após enriquecer |
| `-n, --no-prompt` | `false` | Gera `*.enriquecido.csv` sem sobrescrever nem perguntar |
| `-m, --max-char <N>` | `3000` | Limite máximo de caracteres por coluna ao enriquecer |
| `-i, --max-info <N>` | `10` | Máximo de documentos correlacionados injetados por linha |
| `-t, --max-item <N>` | `10` | Máximo de NCMs no ranking `[Top NCMs: ...]` da coluna `Descrição NCM` |
| `-c, --clear` | `false` | Limpa a tela antes de iniciar |
| `-E, --efd-keys` | `false` | Lista as chaves da EFD ordenadas |
| `-k, --docs-keys` | `false` | Lista as chaves encontradas nos Documentos Fiscais ordenadas |
| `-x, --exibir-config` | `false` | Exibe os argumentos carregados |
| `-X, --exemplos` | `false` | Exibe exemplos típicos e completos de uso |
| `-v, --verbose` | `false` | Exibe detalhes de cabeçalhos e amostras dos resumos |

## 7. Arquivos gerados

| Arquivo | Conteúdo |
| :-- | :-- |
| `ZZZ-<N>-Info da Receita sobre o Contribuinte.csv` | Linhas retidas, sem duplicatas (BLAKE3) e já enriquecidas (no fluxo `-e` padrão) |
| `ZZZ-<N>-Info da Receita sobre o Contribuinte.enriquecido.csv` | Versão enriquecida separada (quando usado `-ne` ou `-d` sem `-a`) |
| `ZZZ-<N>-...csv-<Modelo>-<Offset>.txt` | Chaves não encontradas na Coluna 1, até 999 por arquivo, prontas para ReceitaNet-BX |
| `chaves_invalidas-nfe.txt`, `chaves_invalidas-cte.txt` | Chaves `55`/`57` da EFD com DV inválido (gerados somente se houver) |

## 8. Arquitetura, garantias e validação

| Módulo | Responsabilidade |
| :-- | :-- |
| `chave.rs` | `Chave([u8; 44])` em pilha (`Copy`), CNPJ alfanumérico (NT 2026.004) e Módulo 11 |
| `cnpj.rs` / `cpf.rs` | `Cnpj([u8; 14])` e `Cpf([u8; 11])` alfanuméricos (`Copy`), DV e formatação |
| `modelo.rs` | Catálogo tipado `ModeloDoc` (Tabela 4.1.1 SPED/DF-e) |
| `grafo.rs` | Union-Find (DSU) separado por `ModeloDoc`; associações entre modelos sem fundir grupos |
| `layout.rs` | Fonte única das 56 colunas de Docs (`DocsFiscais`) e 42 da EFD (`EfdContrib`) |
| `efd.rs` | Leitura da EFD, saneamento seletivo de DV (55/57), cobertura e exportação em blocos de 999 |
| `docs.rs` | Retenção paralela (`rayon`) e consolidação sem duplicatas (`blake3`) |
| `enriquecer.rs` | Duas passagens para resumos, NCM líder, `[Top NCMs: ...]` e metadados CT-e / NF-e |
| `config.rs` | CLI (`clap`), descoberta dos CSVs e opções de enriquecimento |
| `main.rs` | Orquestração dos fluxos `-e` e `-d` |

### Garantias de projeto

1. A EFD é a fonte da verdade para o universo de auditoria.
2. O XML é a fonte da verdade para correlações; nada é inferido de texto livre.
3. Ausência de dado permanece célula vazia; nunca se inventa `<N/D>` nem placeholder.
4. Chaves saem sempre com 44 caracteres, sem aspas e sem apóstrofos.
5. O DSU só une documentos do mesmo `ModeloDoc`.
6. Todos os dados de teste são 100% fictícios.

### Validação

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
