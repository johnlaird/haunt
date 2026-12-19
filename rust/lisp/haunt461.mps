; HAUNT 4.6.1 (12/2026): original or easy mode.
; Loaded after HAUNTP, HAUNTH, HAUNTO and HAUNTB, which are unchanged.
;
; Original mode is the 1982 game: the first death is undone (for 20
; points), the second one ends the game.
; Easy mode adds the atom EASY to working memory.  Every death after the
; first then costs 200 points and play goes on, and four deaths that used
; to end the game at once (cancer, the speargun on land, the bus without
; tokens) become ordinary deaths.  Becoming a baby still ends the game.
;
; The rules below win over the 1982 rules by OPS4's conflict resolution
; alone: each one matches everything the rule it replaces matches, plus
; something more (EASY, or one more copy of DIE/ODIE/BDIE).


;;; Asking for the mode, after "Have you played before?" (and the
;;; welcome text for a novice).  The 1982 rule ((first) --> (PLACE bus
;;; stop) READ) fires once MODE-CHOSEN is there.

(system
((first) & =A (<not> MODE-CHOSEN) --> (<DELETE> =A)
(<WRITE> |Original mode is the game as it was in 1982: die twice and it is over.|)
(<WRITE> |In easy mode a death costs you 200 points, but you play on.|)
(<WRITE> |Original or easy mode?[original]|)
(MODE (<read>)) (<WRITE> | |)))

; The catch-all comes first: among equally specific rules OPS4 prefers
; the one defined last.
(system
((MODE ! =X) & =A --> (<DELETE> =A) (first) MODE-CHOSEN
(<WRITE> |I assume that was ORIGINAL!|)))

(system
((MODE) & =A --> (<DELETE> =A) (first) MODE-CHOSEN))

(system
((MODE (<any> original o orig)) & =A --> (<DELETE> =A) (first) MODE-CHOSEN))

(system
((MODE (<any> easy e)) & =A --> (<DELETE> =A) (first) MODE-CHOSEN EASY
(<WRITE> |Easy mode.  Death will cost you, but it will not stop you.|)))


;;; Dying again in easy mode.  Each rule removes DIED and takes 180
;;; points, so the 1982 revival rule for the region (with its own 20
;;; points, its messages and, in the house, dropping what you hold in the
;;; closet) runs again instead of the rule that ends the game.

(system
(DIE DIE DIE DIED & =D EASY (score =Q) & =C --> (<DELETE> =D) (<DELETE> =C)
(score (<-> =Q 180))
(<WRITE> | |)
(<WRITE> |A cold voice rises from the floorboards:|)
(<WRITE> |'Again?  I am tempted to make you haunt this house forever,|)
(<WRITE> | to rattle chains in the attic with the rest of us...|)
(<WRITE> | But no.  Play on.  It will cost you 200 points.'|)
(<WRITE> |Somewhere above you, something laughs.|)))

(system
(ODIE ODIE ODIE ODIE DIED & =D EASY (score =Q) & =C --> (<DELETE> =D) (<DELETE> =C)
(score (<-> =Q 180))
(<WRITE> | |)
(<WRITE> |A voice drifts across the lawn from the dark windows of the mansion:|)
(<WRITE> |'Again?  I am tempted to make you haunt these grounds forever,|)
(<WRITE> | wandering the lawn with the rest of us...|)
(<WRITE> | But no.  Play on.  It will cost you 200 points.'|)
(<WRITE> |The trees rustle, though there is no wind.|)))

(system
(BDIE BDIE DIED & =D EASY (score =Q) & =C --> (<DELETE> =D) (<DELETE> =C)
(score (<-> =Q 180))
(<WRITE> | |)
(<WRITE> |A voice bubbles up from the deep:|)
(<WRITE> |'Again?  I am tempted to make you haunt these waters forever,|)
(<WRITE> | drifting with the drowned and the rest of us...|)
(<WRITE> | But no.  Play on.  It will cost you 200 points.'|)
(<WRITE> |Something cold brushes past your leg.|)))


;;; Deaths that ended the game at once in 1982 become ordinary deaths in
;;; easy mode.  Each rule has the left-hand side of the 1982 rule plus EASY.

; cancer from the cigarette (HAUNTP)
(SYSTEM
 ((PLACE ! =X) (CANCERTIME IS =TIME) & =A
  (TIME IS =TIME)
  (TIME IS =TIME)
 (LIKES ! =B)
 EASY
  -->
(<DELETE> =A)
  (<WRITE> |Your wicked and lusty life has finally caught up with you.|)
  (<WRITE> |That cigarette you had with the| (<CAPTOSM> ! =B) |has caused cancer to|)
  (<WRITE> |spread throughout your lungs. COUGH!! COUGH!!  You are|)
  (<WRITE> |weakening. Hack!  You're down on your knees. COUGH COUGH!!|)
  (<WRITE> |You keel over and die....|)
  DIE))

; the speargun fired on land (HAUNTP).  The 1982 rule also deleted the
; PLACE element, which the revival needs, so this one keeps it.
(SYSTEM
((PLACE ! =X)  & =C (HOLDS speargun) (speargun IS loaded) & =a
(<not> UNDERWATER) (INPUT shoot ! =f) & =B EASY
--> (<DELETE> =A) (<DELETE> =b) (in ! =X spear)
 (<WRITE> |The gun goes off.  BRRRANG!!!|)
(<WRITE> |The backlash from the speargun snaps your neck!|)
DIE))

; boarding the bus without tokens (HAUNTO).  The 1982 rule only wins when
; none of the boarding rules applies; this one says so explicitly.
(system
((PLACE bus stop) bus-stopped (INPUT enter ! =x) & =A EASY
(<not> (holds token)) (<not> (holds tokens)) (<not> (in token bus stop))
--> (<DELETE> =A)
(<WRITE> |You don't have any tokens.  You sit on the corner and starve to death.|)
ODIE))
