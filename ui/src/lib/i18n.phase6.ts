export const enPhase6 = {
  searchViewMode: 'Results view',
  searchViewFlat: 'Flat',
  searchViewGrouped: 'Grouped by user',
  searchGroupedRegion: 'Search results grouped by user',
  searchGroupToggle: '{username}, {count} results',
  searchGroupResultCount: '{count} results',
  searchGroupExpand: 'Expand',
  searchGroupCollapse: 'Collapse',
  searchGroupExpandAll: 'Expand all',
  searchGroupCollapseAll: 'Collapse all',
  searchGroupScore: 'Quality score',
  searchGroupActions: 'Result actions',
} as const;

export type Phase6TranslationKey = keyof typeof enPhase6;

export const frPhase6: Record<Phase6TranslationKey, string> = {
  searchViewMode: 'Affichage des résultats',
  searchViewFlat: 'À plat',
  searchViewGrouped: 'Groupés par utilisateur',
  searchGroupedRegion: 'Résultats de recherche groupés par utilisateur',
  searchGroupToggle: '{username}, {count} résultats',
  searchGroupResultCount: '{count} résultats',
  searchGroupExpand: 'Développer',
  searchGroupCollapse: 'Réduire',
  searchGroupExpandAll: 'Tout développer',
  searchGroupCollapseAll: 'Tout réduire',
  searchGroupScore: 'Score de qualité',
  searchGroupActions: 'Actions du résultat',
};
