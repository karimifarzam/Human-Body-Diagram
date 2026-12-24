// Muscles whose parts pull in different directions are followed part by part.
// Everything else is followed as one unit under its own name.
export const UNITS: Record<string, string[]> = {
  'Upper trapezius': ['Ascending part of trapezius muscle'],
  'Middle trapezius': ['Transverse part of trapezius muscle'],
  'Lower trapezius': ['Descending part of trapezius muscle'],
  'Front deltoid': ['Clavicular part of deltoid muscle'],
  'Middle deltoid': ['Acromial part of deltoid muscle'],
  'Rear deltoid': ['Scapular spinal part of deltoid muscle'],
  'Upper pectoralis major': ['Clavicular head of pectoralis major muscle'],
  'Lower pectoralis major': ['Sternocostal head of pectoralis major muscle', '(Abdominal part of pectoralis major muscle)'],
  'Triceps, long head': ['Long head of triceps brachii'],
  'Triceps, short heads': ['Lateral head of triceps brachii', 'Medial head of triceps brachii'],
  'Biceps femoris, long head': ['Long head of biceps femoris'],
}

/** Whole muscle that each split unit belongs to */
export const WHOLE: Record<string, string> = {
  'Upper trapezius': 'Trapezius', 'Middle trapezius': 'Trapezius', 'Lower trapezius': 'Trapezius',
  'Front deltoid': 'Deltoid', 'Middle deltoid': 'Deltoid', 'Rear deltoid': 'Deltoid',
  'Upper pectoralis major': 'Pectoralis major', 'Lower pectoralis major': 'Pectoralis major',
  'Triceps, long head': 'Triceps brachii', 'Triceps, short heads': 'Triceps brachii',
  'Biceps femoris, long head': 'Biceps femoris',
}
