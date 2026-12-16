//! Fecho transitivo fiscal via Union-Find (DSU).
//!
//! Modela as relações entre CT-es (subcontratação, redespacho, complementares)
//! e propaga o vínculo CT-e / NF-e em tempo quase linear, sem materializar
//! cliques completos.

use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

use crate::Chave;

/// Mapa de relações entre chaves (CT-e para NF-es, NF-e para CT-es ou CT-e para CT-es).
pub type MapaChaves = HashMap<Chave, HashSet<Chave>>;

/// Union-Find com compressão iterativa de caminho e união por rank.
///
/// `find` é iterativo: não há recursão, logo não há estouro de pilha em cadeias
/// de dezenas de milhares de CT-es.
#[derive(Debug, Clone, Default)]
struct DisjointSet {
    parent: Vec<usize>,
    rank: Vec<u8>,
}

impl DisjointSet {
    #[inline]
    fn make_set(&mut self) -> usize {
        let id = self.parent.len();
        self.parent.push(id);
        self.rank.push(0);
        id
    }

    fn find(&mut self, i: usize) -> usize {
        let mut root = i;
        while root != self.parent[root] {
            root = self.parent[root];
        }

        let mut curr = i;
        while curr != root {
            let next = self.parent[curr];
            self.parent[curr] = root;
            curr = next;
        }

        root
    }

    #[inline]
    fn union(&mut self, i: usize, j: usize) {
        let root_i = self.find(i);
        let root_j = self.find(j);

        if root_i != root_j {
            match self.rank[root_i].cmp(&self.rank[root_j]) {
                Ordering::Less => self.parent[root_i] = root_j,
                Ordering::Greater => self.parent[root_j] = root_i,
                Ordering::Equal => {
                    self.parent[root_i] = root_j;
                    self.rank[root_j] = self.rank[root_j].saturating_add(1);
                }
            }
        }
    }
}

/// Representação compacta `O(V)` das componentes conexas de CT-es.
///
/// Substitui a materialização quadrática `O(k²)` de cliques completos em cadeias
/// longas de subcontratação, redespacho e complemento.
#[derive(Debug, Default)]
pub struct CteComponents {
    /// Índice da componente de cada CT-e participante.
    pub cte_to_comp: HashMap<Chave, usize>,
    /// Membros ordenados de cada componente (somente componentes com 2 ou mais).
    pub components: Vec<Vec<Chave>>,
}

impl CteComponents {
    /// Calcula componentes conexas em `O(V + E * α(V))` de tempo e `O(V)` de RAM.
    ///
    /// A união ocorre durante a leitura: nenhuma aresta é materializada.
    pub fn from_adj(adj: &MapaChaves) -> Self {
        fn intern(
            chave: Chave,
            key_to_id: &mut HashMap<Chave, usize>,
            id_to_key: &mut Vec<Chave>,
            dsu: &mut DisjointSet,
        ) -> usize {
            if let Some(&id) = key_to_id.get(&chave) {
                return id;
            }
            let id = dsu.make_set();
            key_to_id.insert(chave, id);
            id_to_key.push(chave);
            id
        }

        let mut key_to_id: HashMap<Chave, usize> = HashMap::new();
        let mut id_to_key: Vec<Chave> = Vec::new();
        let mut dsu = DisjointSet::default();

        // Barreira estrita (Mandamento 12): o DSU só une documentos do mesmo modelo fiscal.
        for (&u_key, neighbors) in adj {
            let u = intern(u_key, &mut key_to_id, &mut id_to_key, &mut dsu);
            for &v_key in neighbors {
                if v_key.modelo() != u_key.modelo() {
                    continue;
                }
                let v = intern(v_key, &mut key_to_id, &mut id_to_key, &mut dsu);
                dsu.union(u, v);
            }
        }

        let mut groups: HashMap<usize, Vec<Chave>> = HashMap::new();
        for (id, &chave) in id_to_key.iter().enumerate() {
            groups.entry(dsu.find(id)).or_default().push(chave);
        }

        let mut cte_to_comp = HashMap::new();
        let mut components = Vec::with_capacity(groups.len());

        for mut members in groups.into_values() {
            if members.len() <= 1 {
                continue;
            }
            members.sort_unstable();
            let comp_id = components.len();
            for &chave in &members {
                cte_to_comp.insert(chave, comp_id);
            }
            components.push(members);
        }

        Self {
            cte_to_comp,
            components,
        }
    }

    /// Todos os CT-es da mesma componente conexa de `cte` (vazio se isolado).
    #[inline]
    pub fn related_ctes(&self, cte: Chave) -> &[Chave] {
        self.cte_to_comp
            .get(&cte)
            .map(|&id| self.components[id].as_slice())
            .unwrap_or(&[])
    }
}

/// Propagação e inversão do grafo bipartido CT-e / NF-e.
pub trait GraphExtension {
    /// Propaga as NF-es entre todos os CT-es da mesma componente conexa.
    fn expand_nfes_por_componentes(&mut self, comps: &CteComponents);

    /// Inverte as arestas: de CT-e para NF-e passa a NF-e para CT-es.
    fn get_nfe_ctes(&self) -> Self;
}

impl GraphExtension for MapaChaves {
    fn expand_nfes_por_componentes(&mut self, comps: &CteComponents) {
        for members in &comps.components {
            let mut union_nfes: HashSet<Chave> = HashSet::new();
            for cte in members {
                if let Some(nfes) = self.get(cte) {
                    union_nfes.extend(nfes.iter().copied());
                }
            }

            if union_nfes.is_empty() {
                continue;
            }

            for cte in members {
                self.entry(*cte)
                    .or_default()
                    .extend(union_nfes.iter().copied());
            }
        }
    }

    fn get_nfe_ctes(&self) -> Self {
        let mut nfe_ctes = MapaChaves::new();
        for (&cte, nfes) in self {
            for &nfe in nfes {
                nfe_ctes.entry(nfe).or_default().insert(cte);
            }
        }
        nfe_ctes
    }
}

/// Correlações prontas para consulta: NF-es por CT-e já expandidas pela
/// componente, o índice invertido e as componentes de CT-es.
#[derive(Debug, Default)]
pub struct Grafo {
    pub cte_nfes: MapaChaves,
    pub nfe_ctes: MapaChaves,
    pub componentes: CteComponents,
    /// Relações diretas entre modelos distintos (mantidas sem unir componentes DSU).
    pub associacoes_entre_modelos: MapaChaves,
}

impl Grafo {
    /// Une documentos de mesmo modelo em `cte_cte`, propaga `cte_nfes` por
    /// componente e preserva associações entre modelos diferentes no grafo.
    pub fn new(mut cte_nfes: MapaChaves, cte_cte: &MapaChaves) -> Self {
        let componentes = CteComponents::from_adj(cte_cte);
        cte_nfes.expand_nfes_por_componentes(&componentes);
        let nfe_ctes = cte_nfes.get_nfe_ctes();

        let mut associacoes_entre_modelos = MapaChaves::new();
        for (&u, vizinhos) in cte_cte {
            for &v in vizinhos {
                if u.modelo() != v.modelo() {
                    associacoes_entre_modelos.entry(u).or_default().insert(v);
                    associacoes_entre_modelos.entry(v).or_default().insert(u);
                }
            }
        }

        Self {
            cte_nfes,
            nfe_ctes,
            componentes,
            associacoes_entre_modelos,
        }
    }

    /// Acrescenta a `destino` as chaves correlacionadas a `chave`: CT-es de uma
    /// NF-e, NF-es de um CT-e, associações entre modelos distintos e os demais
    /// documentos da mesma componente.
    ///
    /// NF-es de um mesmo CT-e não são correlatas entre si.
    pub fn adicionar_correlacionadas(&self, chave: Chave, destino: &mut HashSet<Chave>) {
        for mapa in [
            &self.nfe_ctes,
            &self.cte_nfes,
            &self.associacoes_entre_modelos,
        ] {
            if let Some(itens) = mapa.get(&chave) {
                destino.extend(itens.iter().copied());
            }
        }

        destino.extend(
            self.componentes
                .related_ctes(chave)
                .iter()
                .copied()
                .filter(|cte| *cte != chave),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cte(n: u32) -> Chave {
        Chave::new(&format!("1111111111111111111157{n:022}")).unwrap()
    }

    fn nfe(n: u32) -> Chave {
        Chave::new(&format!("1111111111111111111155{n:022}")).unwrap()
    }

    fn conectar(grafo: &mut MapaChaves, de: Chave, para: Chave) {
        grafo.entry(de).or_default().insert(para);
    }

    fn validar_grupo_conexo(comps: &CteComponents, membros: &[Chave]) {
        for &membro in membros {
            let grupo = comps.related_ctes(membro);
            assert_eq!(grupo.len(), membros.len(), "tamanho da componente");
            for &outro in membros {
                assert!(grupo.contains(&outro), "membro ausente da componente");
            }
        }
    }

    #[test]
    fn grafo_expande_nfes_pela_componente_e_inverte_o_indice() {
        let cte_nfes = MapaChaves::from([(cte(1), HashSet::from([nfe(1)]))]);
        let cte_cte = MapaChaves::from([(cte(2), HashSet::from([cte(1)]))]);
        let grafo = Grafo::new(cte_nfes, &cte_cte);

        assert_eq!(grafo.cte_nfes[&cte(2)], HashSet::from([nfe(1)]));
        assert_eq!(grafo.nfe_ctes[&nfe(1)], HashSet::from([cte(1), cte(2)]));
    }

    #[test]
    fn grafo_correlaciona_nfe_com_ctes_e_nao_com_nfes_irmas() {
        let cte_nfes = MapaChaves::from([(cte(1), HashSet::from([nfe(1), nfe(2)]))]);
        let cte_cte = MapaChaves::from([(cte(1), HashSet::from([cte(2)]))]);
        let grafo = Grafo::new(cte_nfes, &cte_cte);

        let mut da_nfe = HashSet::new();
        grafo.adicionar_correlacionadas(nfe(1), &mut da_nfe);
        assert_eq!(da_nfe, HashSet::from([cte(1), cte(2)]));

        let mut do_cte = HashSet::new();
        grafo.adicionar_correlacionadas(cte(2), &mut do_cte);
        assert_eq!(do_cte, HashSet::from([cte(1), nfe(1), nfe(2)]));

        let mut desconhecida = HashSet::new();
        grafo.adicionar_correlacionadas(nfe(99), &mut desconhecida);
        assert!(desconhecida.is_empty());
    }

    fn doc(modelo: &str, n: u32) -> Chave {
        Chave::new(&format!("11111111111111111111{modelo}{n:022}")).unwrap()
    }

    /// Regressão (Mandamento 12): o DSU nunca une modelos distintos, mas preserva
    /// a associação direta entre eles no grafo.
    #[test]
    fn dsu_separa_modelos_e_mantem_associacao_entre_modelos() {
        let cte_a = doc("57", 1);
        let cte_b = doc("57", 2);
        let cte_os_a = doc("67", 1);
        let cte_os_b = doc("67", 2);
        let nota = nfe(1);

        let mut adj = MapaChaves::new();
        conectar(&mut adj, cte_a, cte_b);
        conectar(&mut adj, cte_b, cte_os_a);
        conectar(&mut adj, cte_os_a, cte_os_b);

        let grafo = Grafo::new(MapaChaves::from([(cte_a, HashSet::from([nota]))]), &adj);

        assert_eq!(grafo.componentes.related_ctes(cte_a), &[cte_a, cte_b]);
        assert_eq!(
            grafo.componentes.related_ctes(cte_os_a),
            &[cte_os_a, cte_os_b]
        );
        assert!(grafo.cte_nfes.contains_key(&cte_b));
        assert!(!grafo.cte_nfes.contains_key(&cte_os_a));

        let mut corr = HashSet::new();
        grafo.adicionar_correlacionadas(cte_b, &mut corr);
        assert_eq!(corr, HashSet::from([cte_a, cte_os_a, nota]));
    }

    #[test]
    fn dsu_componentes_heterogeneas_e_propagacao() {
        let mut grafo = MapaChaves::new();

        grafo.insert(cte(0), HashSet::new());

        conectar(&mut grafo, cte(1), cte(2));

        conectar(&mut grafo, cte(3), cte(4));
        conectar(&mut grafo, cte(4), cte(5));

        conectar(&mut grafo, cte(6), cte(7));
        conectar(&mut grafo, cte(6), cte(8));
        conectar(&mut grafo, cte(8), cte(9));
        conectar(&mut grafo, cte(9), cte(10));
        conectar(&mut grafo, cte(10), cte(7));

        for i in 12..=18 {
            conectar(&mut grafo, cte(11), cte(i));
        }

        for (a, b) in [
            (19, 20),
            (20, 21),
            (20, 22),
            (21, 23),
            (22, 23),
            (23, 24),
            (24, 25),
            (25, 26),
            (25, 27),
            (26, 28),
            (27, 29),
            (28, 30),
            (29, 30),
        ] {
            conectar(&mut grafo, cte(a), cte(b));
        }

        let comps = CteComponents::from_adj(&grafo);

        assert!(comps.related_ctes(cte(0)).is_empty());
        validar_grupo_conexo(&comps, &[cte(1), cte(2)]);
        validar_grupo_conexo(&comps, &[cte(3), cte(4), cte(5)]);
        validar_grupo_conexo(&comps, &[cte(6), cte(7), cte(8), cte(9), cte(10)]);
        validar_grupo_conexo(&comps, &(11..=18).map(cte).collect::<Vec<_>>());
        validar_grupo_conexo(&comps, &(19..=30).map(cte).collect::<Vec<_>>());

        assert!(!comps.related_ctes(cte(19)).contains(&cte(6)));
        assert_eq!(comps.cte_to_comp.len(), 30);

        let mut cte_nfes = MapaChaves::from([
            (cte(19), HashSet::from([nfe(1)])),
            (cte(30), HashSet::from([nfe(2)])),
        ]);
        cte_nfes.expand_nfes_por_componentes(&comps);
        assert_eq!(
            cte_nfes.get(&cte(24)).unwrap(),
            &HashSet::from([nfe(1), nfe(2)])
        );

        let nfe_ctes = cte_nfes.get_nfe_ctes();
        assert_eq!(nfe_ctes.get(&nfe(1)).unwrap().len(), 12);
    }

    /// Gerador pseudoaleatório determinístico: dispensa dependências.
    struct Xorshift(u64);

    impl Xorshift {
        fn proximo(&mut self, limite: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % limite as u64) as usize
        }
    }

    /// Oráculo ingênuo: busca em pilha nas arestas CT-e / CT-e, sem direção.
    fn alcance(arestas: &MapaChaves, inicio: Chave) -> HashSet<Chave> {
        let mut vizinhos: HashMap<Chave, Vec<Chave>> = HashMap::new();
        for (&de, paras) in arestas {
            for &para in paras {
                vizinhos.entry(de).or_default().push(para);
                vizinhos.entry(para).or_default().push(de);
            }
        }

        let mut visitados = HashSet::from([inicio]);
        let mut pilha = vec![inicio];

        while let Some(atual) = pilha.pop() {
            for &vizinho in vizinhos.get(&atual).into_iter().flatten() {
                if visitados.insert(vizinho) {
                    pilha.push(vizinho);
                }
            }
        }

        visitados
    }

    /// Guarda de regressão: em 300 grafos aleatórios o DSU coincide com a busca
    /// ingênua, e o índice invertido é consistente com o direto.
    #[test]
    fn propriedade_grafo_coincide_com_o_oraculo_em_grafos_aleatorios() {
        const CTES: usize = 12;
        let ctes: Vec<Chave> = (1..=CTES as u32).map(cte).collect();

        for semente in 1..=300u64 {
            let mut rng = Xorshift(semente.wrapping_mul(0x9E37_79B9_7F4A_7C15));

            let mut cte_cte = MapaChaves::new();
            for _ in 0..rng.proximo(14) {
                let (a, b) = (rng.proximo(CTES), rng.proximo(CTES));
                cte_cte.entry(ctes[a]).or_default().insert(ctes[b]);
            }

            let mut cte_nfes = MapaChaves::new();
            for _ in 0..rng.proximo(16) {
                let (c, n) = (rng.proximo(CTES), rng.proximo(8));
                cte_nfes
                    .entry(ctes[c])
                    .or_default()
                    .insert(nfe(n as u32 + 1));
            }

            let grafo = Grafo::new(cte_nfes.clone(), &cte_cte);

            for &atual in &ctes {
                let componente = alcance(&cte_cte, atual);
                let esperado: HashSet<Chave> = componente
                    .iter()
                    .filter_map(|c| cte_nfes.get(c))
                    .flatten()
                    .copied()
                    .collect();
                let obtido = grafo.cte_nfes.get(&atual).cloned().unwrap_or_default();
                assert_eq!(obtido, esperado, "NF-es de {atual} (semente {semente})");

                let relacionados: HashSet<Chave> = grafo
                    .componentes
                    .related_ctes(atual)
                    .iter()
                    .copied()
                    .collect();
                let esperados = if componente.len() > 1 {
                    componente
                } else {
                    HashSet::new()
                };
                assert_eq!(relacionados, esperados, "componente (semente {semente})");
            }

            for (nfe_atual, ctes_da_nfe) in &grafo.nfe_ctes {
                for cte_atual in ctes_da_nfe {
                    assert!(grafo.cte_nfes[cte_atual].contains(nfe_atual));
                }
            }

            let direto: usize = grafo.cte_nfes.values().map(HashSet::len).sum();
            let inverso: usize = grafo.nfe_ctes.values().map(HashSet::len).sum();
            assert_eq!(direto, inverso, "semente {semente}");
        }
    }
}
