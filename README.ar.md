<div dir="rtl">

<p align="center"><img src="docs/sign.svg" width="72" height="72" alt=""></p>
<h1 align="center">Grepback</h1>
<p align="center"><b>اكتب أي كلمة، وشاهد قصة حياتها في شيفرتك: متى جاءت، وكم مرة وردت، ومتى اختفت، ولماذا.</b></p>
<p align="center"><a href="README.md">English</a> | العربية</p>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/boston-ar-dark.png"><img src="docs/boston-ar.png" alt="الكلمة Boston في مشروع python-stdnum مرسومة شكلًا بين طبقات السنين، والأحدث في الأعلى. تبدأ رفيعة في يوليو 2010، وتتسع كل سنة حتى 526 مرة، ثم تنقطع دفعة واحدة في 3 مايو 2026."></picture>

في مكتبة بايثون لأرقام الهوية ورد شارع في بوسطن في 524 ملفًا من 804 ملفات: العنوان البريدي في نص الرخصة. وفي مايو 2026 أزال تغيير واحد المرات الـ526 كلها. ولن تجد ذلك بالبحث في ملفات اليوم.

في مشروعك:

<div dir="ltr">

```
grepback Boston
```

</div>

| سؤالك | ما تكتبه |
|---|---|
| هل كان هذا هنا من قبل، ولماذا اختفى؟ | <code dir="ltr">grepback getUser --why</code> |
| أوقف البناء إن زاد الاسم القديم من جديد | <code dir="ltr">grepback getUser --at-most 8</code> |
| متى يختفي الاسم القديم؟ | <code dir="ltr">grepback getUser --to fetchUser</code> |
| ما الجديد منذ آخر إصدار؟ | <code dir="ltr">grepback --new v2.1</code> |

السجل كله في صفحة واحدة تُفتح في أي متصفح، حتى بلا إنترنت: <code dir="ltr">grepback --page history.html</code>. وهي بالعربية والإنجليزية.

تعمل مع كل مشروع له سجل git. تقرأ فقط، ولا يخرج شيء من حاسوبك. وقبل أن تقول إن كلمة اختفت أو لم ترد قط، تبحث أيضًا في الفروع المضمومة وفي الملفات التي لا تحسبها.

في سجل مُختلَق من 40,000 تغيير على Apple M5 يستغرق السؤال الأول 0.3 ثانية، لأن الكلمات كلها تُحسب دفعة واحدة. وكل سؤال بعده يستغرق 7 أجزاء من الألف من الثانية. أما <code dir="ltr">git log -S</code> فيحتاج إلى 1.9 ثانية لكل كلمة، أو 0.4 بعشر عمليات متوازية. ولسؤال واحد فقط يكفي git وحده في الغالب.

**لم يكتمل بعد:** لا يوجد برنامج جاهز للتنزيل. للبناء بنفسك: <code dir="ltr">./build.sh</code> ينتج البرنامج <code dir="ltr">target/release/grepback</code> وصفحة للمشاهدة <code dir="ltr">lab/page.html</code> (جُرّب على Mac مع Rust 1.101، بلا أي مكتبة أخرى). و<code dir="ltr">./check.sh</code> يشغّل كل الفحوص. مجاني برخصة MIT. ساعدت أدوات الذكاء الاصطناعي في العمل.

</div>
