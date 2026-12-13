// Checks equations in Office Math with the validator of Microsoft's Open XML
// SDK, which knows the schema of Word's files and some rules beyond it.
//
//   omml-check [--docx FILE] < formulas
//
// Each line of the input is one <m:oMath> element, with a name for it before
// a tab if wanted. The exit status is 1 if any of them is not valid. With
// --docx, they are also written to a Word document, to be looked at in Word.
//
// This says whether a file is well made. It does not say what Word shows.

using DocumentFormat.OpenXml;
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Validation;
using DocumentFormat.OpenXml.Wordprocessing;
using OfficeMath = DocumentFormat.OpenXml.Math.OfficeMath;

string? path = null;
if (args is ["--docx", var file])
{
    path = file;
}
else if (args.Length > 0)
{
    Console.Error.WriteLine("usage: omml-check [--docx FILE] < formulas");
    return 2;
}

Console.InputEncoding = System.Text.Encoding.UTF8;
Console.OutputEncoding = System.Text.Encoding.UTF8;
var body = new Body();
var names = new List<string>();
int failures = 0;
while (Console.In.ReadLine() is { } line)
{
    if (line.Length == 0)
    {
        continue;
    }
    int tab = line.IndexOf('\t');
    string name = tab < 0 ? "" : line[..tab];
    string xml = line[(tab + 1)..];
    try
    {
        // Reading all of it finds XML that is not well formed.
        var math = new OfficeMath(xml);
        _ = math.Descendants().Count();
        var paragraph = new Paragraph();
        if (name.Length > 0)
        {
            paragraph.Append(new Run(new Text(name + "   ") { Space = SpaceProcessingModeValues.Preserve }));
        }
        paragraph.Append(math);
        body.Append(paragraph);
        names.Add(name.Length > 0 ? name : xml);
    }
    catch (Exception error) when (error is System.Xml.XmlException or ArgumentException or InvalidOperationException)
    {
        failures++;
        Console.WriteLine($"{(name.Length > 0 ? name : xml)}: {error.Message}");
    }
}

using var stream = new MemoryStream();
using (var document = WordprocessingDocument.Create(stream, WordprocessingDocumentType.Document))
{
    var main = document.AddMainDocumentPart();
    main.Document = new Document(body);
    main.Document.Save();
    var paragraphs = body.Elements<Paragraph>().ToList();
    // The default stops after 1000.
    var validator = new OpenXmlValidator(FileFormatVersions.Microsoft365) { MaxNumberOfErrors = 0 };
    foreach (var error in validator.Validate(document))
    {
        failures++;
        var paragraph = error.Node as Paragraph ?? error.Node?.Ancestors<Paragraph>().FirstOrDefault();
        int at = paragraph is null ? -1 : paragraphs.IndexOf(paragraph);
        Console.WriteLine($"{(at < 0 ? "the document" : names[at])}: {error.Description}");
    }
}
if (path is not null)
{
    File.WriteAllBytes(path, stream.ToArray());
}
Console.WriteLine($"{names.Count} formulas, {failures} problems");
return names.Count > 0 && failures == 0 ? 0 : 1;
