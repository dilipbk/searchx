namespace Ferrolight.Shell;

/// <summary>
/// Keeps the search field and the model in step, holding the text the two last
/// agreed on. The field raises its change a moment after its text changes, so
/// the model can be drawn while the field holds typing it has not seen; that
/// typing is passed on, not wiped (#107). The model's text for the field is
/// what the core makes of it, which can differ from what the field was told: a
/// space typed at the start of the field after a chip joins the text that names
/// the Scope, and a Scope pasted with its space becomes the chip. Whatever the
/// field is told counts as agreed, so the next draw writes the model's text back
/// instead of telling it the same text again, without end.
/// </summary>
/// <param name="model">The model told what the field holds, and drawn from.</param>
public sealed class FieldSync(SearchModel model)
{
    /// <summary>The text the field and the model last held together.</summary>
    private string _agreed = "";

    /// <summary>How often the model was drawn while the field held typing it had not seen yet, which was kept.</summary>
    public int TypingKept { get; private set; }

    /// <summary>The field said its text became <paramref name="field"/>: the model is told, unless it holds it already.</summary>
    public void TextChanged(string field)
    {
        if (field != model.FieldText)
        {
            Tell(field);
        }
    }

    /// <summary>
    /// The model is being drawn while the field holds <paramref name="field"/>.
    /// <see cref="FieldDraw.ShowQuery"/>: the field is to be given the model's
    /// <see cref="SearchModel.FieldText"/>. <see cref="FieldDraw.TellModel"/>: the
    /// model has been told the field's text, and was drawn again as it changed, so
    /// this drawing stops. <see cref="FieldDraw.Agrees"/>: nothing to do.
    /// </summary>
    public FieldDraw Draw(string field)
    {
        var draw = SearchField.Decide(field, model.FieldText, _agreed);
        if (draw == FieldDraw.TellModel)
        {
            TypingKept++;
            Tell(field);
        }
        else
        {
            _agreed = model.FieldText;
        }
        return draw;
    }

    /// <summary>
    /// Tells the model the field holds <paramref name="field"/>, agreed first: if
    /// the model then holds other text for the field, drawing it shows that text
    /// rather than telling it again.
    /// </summary>
    private void Tell(string field)
    {
        _agreed = field;
        model.EditField(field);
    }
}
