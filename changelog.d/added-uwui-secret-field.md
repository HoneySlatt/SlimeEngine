- A secret field of text, as a password: `Element::secret_field`, drawn masked, one `uwui::tree::MASK`
  for each character, the caret and the selection on the mask, a word its whole text. Screen
  readers read it as `PasswordInput`, its value the mask, without runs; agents read its role and
  name alone and cannot set it; it copies and cuts nothing, keeps no undo, and the host's questions
  about it answer nothing. The program reads its text as any field's (ADR-0319).
