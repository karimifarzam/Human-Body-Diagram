// Where to start in each system: structures worth a look, and why.
import type { System } from '../body/systems.ts'

/** `hers`: how the female body differs there, said first when that one is on show */
export const IDEAS: Record<System, { title: string; say: string; hers?: string; list: [name: string, why: string][] }> = {
  skin: {
    title: 'What the surface tells',
    say: 'Pick a landmark, or drag the depth line down to go inside.',
    hers: 'This body is about 12 cm shorter than the male one, with narrower shoulders and hips that are just as wide.',
    list: [
      ['Carotid triangle', 'Where you feel the pulse in the neck'],
      ['Cubital fossa', 'The crook of the elbow, where blood is drawn'],
      ['Radial foveola', 'The hollow beside the thumb when you stretch it'],
      ['Triangle of auscultation', 'The thinnest place to listen to a lung'],
      ['Femoral triangle', 'The leg’s main artery runs just beneath'],
      ['Popliteal fossa', 'The hollow behind the knee'],
      ['Philtrum', 'The groove above the lip'],
    ],
  },
  fat: {
    title: 'Between skin and fascia',
    say: 'Fat sits in small chambers here, between walls of fibre that tie the skin down. It stores energy, holds warmth and takes knocks. Veins, nerves and lymph vessels run through it.',
    hers: 'Women carry more of this layer than men, above all at the hips, the thighs and the breasts.',
    list: [
      ['Adipose tissue of breast', 'Most of the breast, around its glands'],
      ['Heel fat pad', 'Closed chambers that take the shock of every step'],
      ['Membranous layer of subcutaneous tissue of abdomen', 'A sheet in the belly’s fat, strong enough to hold a stitch'],
      ['Buccal fat pad', 'Fills the cheek, and lets the chewing muscles glide'],
      ['Fat body of orbit', 'The cushion the eye turns in'],
      ['Perirenal fat capsule', 'Packs the kidney and keeps it in place'],
      ['Subcutaneous olecranon bursa', 'Lets the skin slide over the tip of the elbow'],
      ['Great saphenous vein', 'Climbs through this layer from ankle to groin'],
      ['Auricular cartilage', 'What gives the ear its shape'],
    ],
  },
  fascia: {
    title: 'One long wrapping',
    say: 'A sheet of crossing fibres covers every muscle, thin as film in some places and tough as strap in others. Pick a stretch of it, or tap it on the body.',
    list: [
      ['Fascia lata', 'A tight stocking around the thigh'],
      ['Iliotibial tract', 'The strap down the outer thigh, sore in many runners'],
      ['Posterior layer of thoracolumbar fascia', 'Ties the back and arms to the hips'],
      ['Crural fascia', 'Packs the calf, so each step pumps blood home'],
      ['Plantar aponeurosis', 'The bowstring under the arch of the foot'],
      ['Flexor retinaculum of wrist', 'The roof of the carpal tunnel'],
      ['Palmar aponeurosis', 'Holds the skin of the palm still when you grip'],
      ['Epicranial aponeurosis', 'Slides over the skull when you raise your brows'],
    ],
  },
  muscle: {
    title: 'Under the surface',
    say: 'Pick a muscle you cannot see from outside, or tap anything on the body.',
    hers: 'Women have about a third less muscle than men. The gap is widest in the arms and shoulders.',
    list: [
      ['Levator scapulae', 'Lifts the shoulder blade, under trapezius'],
      ['Psoas major', 'From the spine through the pelvis to the thigh'],
      ['Subscapularis', 'Between the shoulder blade and the ribs'],
      ['Diaphragm', 'The dome that draws every breath'],
      ['Piriformis', 'Deep in the buttock, beside the sciatic nerve'],
      ['Multifidus', 'Steadies the spine one joint at a time'],
      ['Tibialis posterior', 'Holds up the arch from behind the shin'],
      ['Lateral pterygoid', 'Pulls the jaw open from behind the cheekbone'],
    ],
  },
  bone: {
    title: 'The frame',
    say: 'Pick a bone to move it at its joint and see what is attached to it, or tap any bone.',
    hers: 'The pelvis is as wide as in the male body, though the body is 12 cm shorter. Its inlet is rounder and the arch below the pubic bones wider, which leaves room for a birth.',
    list: [
      ['Atlas (C1)', 'The ring that carries the skull'],
      ['Hyoid bone', 'Hangs in the throat and touches no other bone'],
      ['Sphenoid bone', 'The keystone deep inside the skull'],
      ['Scapula', 'A blade that glides over the ribs'],
      ['Scaphoid bone', 'The wrist bone that breaks most often'],
      ['Sacrum', 'Five vertebrae grown into one'],
      ['Femur', 'The longest and strongest bone'],
      ['Patella', 'Grows inside a tendon'],
    ],
  },
  joint: {
    title: 'What holds it together',
    say: 'Pick a joint to bend it about its pivot, or a ligament or disc to see it from within.',
    list: [
      ['Knee joint', 'A hinge that can also turn once it is bent'],
      ['Glenohumeral joint', 'The shoulder: the widest range of any joint'],
      ['Anterior cruciate ligament', 'Stops the shin sliding forward'],
      ['Medial meniscus', 'A crescent that cushions the knee'],
      ['Glenoid labrum', 'Deepens the shallow shoulder socket'],
      ['Intervertebral disc L4-L5', 'Carries the most weight in the spine'],
      ['Articular disc of temporomandibular joint', 'Lets the jaw glide as it opens'],
      ['Anterior talofibular ligament', 'The one a twisted ankle tears'],
    ],
  },
  vessel: {
    title: 'The way around',
    say: 'Pick a vessel, or open Blood to watch the heart drive it.',
    hers: 'The womb and the ovaries have vessels of their own. Those of the ovaries spring from the aorta, up near the kidneys.',
    list: [
      ['Left coronary artery', 'Feeds the heart itself'],
      ['Internal carotid artery', 'The main supply of the brain'],
      ['Vertebral artery', 'Climbs to the brain through the neck bones'],
      ['Hepatic portal vein', 'Carries what you absorb to the liver'],
      ['Azygos vein', 'A second way home, beside the spine'],
      ['Radial artery', 'Where you take the pulse'],
      ['Great saphenous vein', 'The longest vein, from ankle to groin'],
      ['Dorsalis pedis artery', 'The pulse on top of the foot'],
    ],
  },
  nerve: {
    title: 'The wiring',
    say: 'Pick a nerve or a part of the brain, or open Signals to send a command.',
    list: [
      ['Precentral gyrus', 'Where every deliberate movement starts'],
      ['Hippocampus', 'Turns today into memory'],
      ['Thalamus', 'The relay for nearly everything you sense'],
      ['Corpus callosum', 'Joins the two halves of the brain'],
      ['Phrenic nerve', 'Keeps you breathing'],
      ['Median nerve', 'The one pinched in carpal tunnel syndrome'],
      ['Ulnar nerve', 'What you hit when you hit your funny bone'],
      ['Sciatic nerve', 'The thickest nerve in the body'],
    ],
  },
  organ: {
    title: 'The workings',
    say: 'Pick an organ, or tap one on the body.',
    hers: 'Womb, tubes, ovaries and vagina lie between the bladder and the rectum.',
    list: [
      ['Liver', 'The largest gland, under the right ribs'],
      ['Stomach', 'Mixes a meal for two to four hours'],
      ['Pancreas', 'Behind the stomach; makes insulin'],
      ['Kidney', 'Filters all your blood many times a day'],
      ['Suprarenal gland', 'A cap on the kidney that makes adrenaline'],
      ['Uterus', 'A pear-sized muscle that can stretch to hold a child'],
      ['Ovary', 'Holds every egg a woman will ever have'],
      ['Glandular tissue of breast', 'Some twenty lobes that can make milk'],
      ['Prostate', 'Wraps the urethra just below the bladder'],
      ['Testis', 'Makes sperm and testosterone, a little cooler than the body'],
      ['Vermiform appendix', 'A small blind tube at the start of the colon'],
      ['Thyroid gland', 'Sets the pace of the whole body'],
    ],
  },
  lymph: {
    title: 'The way back',
    say: 'What leaks out of the blood returns through these vessels, past nodes that check it for germs. Pick a vessel, a group of nodes or an organ of defence.',
    hers: 'A net of vessels gathers the lymph of the breast. About three quarters of it goes to the armpit.',
    list: [
      ['Thoracic duct', 'Returns the lymph of three quarters of the body'],
      ['Superficial lymphatic vessels of lower limb', 'From the foot up to the groin'],
      ['Axillary nodes', 'Filter the arm and most of the breast'],
      ['Superficial inguinal nodes', 'Filter the leg, in the groin'],
      ['Jugulodigastric node', 'Swells when you have a sore throat'],
      ['Cisterna chyli', 'Its lymph turns milky after a fatty meal'],
      ['Spleen', 'Filters blood and stores defenders'],
      ['Thymus', 'Where T cells are trained'],
    ],
  },
}

/** Where the blood can be followed to, and the vessel that leads there */
export const WAYS: [string, string][] = [
  ['Left coronary artery', 'Heart muscle'], ['Internal carotid artery', 'Brain'], ['Left renal artery', 'Kidney'], ['Common hepatic artery', 'Liver'],
  ['Radial artery', 'Wrist pulse'], ['Femoral artery', 'Thigh'], ['Dorsalis pedis artery', 'Top of the foot'], ['Uterine artery', 'Womb'],
]

/** Offered before anything is typed */
export const TRY = ['Levator scapulae', 'Psoas major', 'Diaphragm', 'Heart', 'Femur', 'Sciatic nerve', 'Knee joint', 'Kidney']

/** Muscles worth sending a signal to, by what they do */
export const PICKS: [string, string][] = [
  ['Biceps brachii', 'Bend the elbow'], ['Opponens pollicis', 'Move the thumb'], ['Diaphragm', 'Take a breath'], ['Levator scapulae', 'Shrug'], ['Masseter', 'Bite'],
  ['Rectus femoris', 'Kick'], ['Gastrocnemius', 'Rise on the toes'], ['Extensor hallucis longus', 'Lift the big toe'],
]

export const FAMOUS: ReadonlySet<string> = new Set([
  ...Object.values(IDEAS).flatMap((i) => i.list.map(([n]) => n)), ...TRY, ...[...WAYS, ...PICKS].map(([n]) => n),
  'Rectus abdominis', 'Gluteus maximus', 'Deltoid', 'Pectoralis major', 'Latissimus dorsi', 'Trapezius', 'Triceps brachii', 'Tibia', 'Humerus', 'Clavicle', 'Skull', 'Brain', 'Aorta', 'Knee joint', 'Shoulder joint', 'Hip joint',
])
