import { NgModule } from '@angular/core';
import { CommonModule } from '@angular/common';
import { NbButtonModule, NbCardModule, NbTooltipModule } from '@nebular/theme';
import { TranslateModule } from '@ngx-translate/core';
import { InsightsComponent } from './insights.component';
import { PipesModule } from '../../pipes/pipes.module';

@NgModule({
  declarations: [InsightsComponent],
  imports: [CommonModule, NbButtonModule, NbCardModule, NbTooltipModule, TranslateModule, PipesModule],
  exports: [InsightsComponent],
})
export class InsightsModule { }
